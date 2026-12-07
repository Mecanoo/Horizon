use serde::Serialize;
use serde_json::Value;
use std::process::Stdio;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct AgyModel {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgyEventPayload {
    pub kind: String,
    pub conversation_id: Option<String>,
    pub text: Option<String>,
    pub error: Option<String>,
}

fn resolve_agy_executable() -> String {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let candidate = std::path::PathBuf::from(local_app_data)
            .join("agy")
            .join("bin")
            .join("agy.exe");
        if candidate.exists() {
            return candidate.to_string_lossy().to_string();
        }
    }
    "agy".to_string()
}

#[tauri::command]
pub async fn list_agy_models() -> Result<Vec<AgyModel>, String> {
    let agy_bin = resolve_agy_executable();
    let mut cmd = Command::new(&agy_bin);
    cmd.arg("models");
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.stdin(Stdio::null());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("No se pudo ejecutar agy models: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut models = Vec::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some((id, label)) = trimmed.split_once('\t') {
            let id = id.trim();
            let label = label.trim();
            if !id.is_empty() && !label.is_empty() {
                models.push(AgyModel {
                    id: id.to_string(),
                    label: label.to_string(),
                });
            }
        }
    }

    Ok(models)
}

#[tauri::command]
pub async fn send_agy_message(
    app: AppHandle,
    prompt: String,
    conversation_id: Option<String>,
    model: Option<String>,
    attachment_path: Option<String>,
) -> Result<(), String> {
    let trimmed = prompt.trim().to_string();
    let attachment = attachment_path.filter(|s| !s.trim().is_empty());
    if trimmed.is_empty() && attachment.is_none() {
        return Err("El mensaje está vacío".to_string());
    }

    let agy_bin = resolve_agy_executable();
    let mut cmd = Command::new(&agy_bin);
    cmd.arg("--output-format").arg("stream-json");

    if let Some(m) = model.filter(|s| !s.trim().is_empty()) {
        cmd.arg("--model").arg(m);
    }

    if let Some(conv_id) = conversation_id.filter(|s| !s.trim().is_empty()) {
        cmd.arg("--conversation").arg(conv_id);
    }

    let final_prompt = if let Some(ref img_path) = attachment {
        if let Some(parent) = std::path::Path::new(img_path).parent() {
            cmd.arg("--add-dir").arg(parent);
        }
        let user_q = if trimmed.is_empty() {
            "Describe qué ves en mi pantalla y ayúdame con ello."
        } else {
            trimmed.as_str()
        };
        format!(
            "El usuario ha adjuntado una captura de su pantalla actual en el archivo: {}\nUsa view_file para ver esa captura y responde a su petición:\n\n{}",
            img_path, user_q
        )
    } else {
        trimmed
    };

    cmd.arg("-p").arg(final_prompt);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.stdin(Stdio::null());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "No se pudo iniciar Antigravity CLI ({}): {}",
            agy_bin, e
        )
    })?;

    let stdout = child.stdout.take().ok_or("No stdout from agy")?;
    let stderr = child.stderr.take();

    tauri::async_runtime::spawn(async move {
        let mut reader = BufReader::new(stdout).lines();
        let mut current_conv_id: Option<String> = None;
        let mut saw_result = false;

        while let Ok(Some(line)) = reader.next_line().await {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Ok(val) = serde_json::from_str::<Value>(line) else {
                continue;
            };

            let event_type = val.get("event").and_then(|v| v.as_str()).unwrap_or("");
            match event_type {
                "init" => {
                    if let Some(cid) = val.get("conversation_id").and_then(|v| v.as_str()) {
                        current_conv_id = Some(cid.to_string());
                        let _ = app.emit(
                            "agy-event",
                            AgyEventPayload {
                                kind: "init".to_string(),
                                conversation_id: Some(cid.to_string()),
                                text: None,
                                error: None,
                            },
                        );
                    }
                }
                "step_update" => {
                    if let Some(su) = val.get("step_update") {
                        let step_type = su.get("step_type").and_then(|v| v.as_str()).unwrap_or("");
                        if step_type == "agent_response" {
                            if let Some(delta) = su.get("text_delta").and_then(|v| v.as_str()) {
                                let _ = app.emit(
                                    "agy-event",
                                    AgyEventPayload {
                                        kind: "delta".to_string(),
                                        conversation_id: current_conv_id.clone(),
                                        text: Some(delta.to_string()),
                                        error: None,
                                    },
                                );
                            }
                        }
                    }
                }
                "result" => {
                    saw_result = true;
                    let res = val.get("result");
                    let status = res
                        .and_then(|r| r.get("status"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("SUCCESS");
                    let cid = res
                        .and_then(|r| r.get("conversation_id"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| current_conv_id.clone());

                    if status == "ERROR" {
                        let err_msg = res
                            .and_then(|r| r.get("error"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("Error desconocido en Antigravity")
                            .to_string();
                        let _ = app.emit(
                            "agy-event",
                            AgyEventPayload {
                                kind: "error".to_string(),
                                conversation_id: cid,
                                text: None,
                                error: Some(err_msg),
                            },
                        );
                    } else {
                        let full_text = res
                            .and_then(|r| r.get("response"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        let _ = app.emit(
                            "agy-event",
                            AgyEventPayload {
                                kind: "done".to_string(),
                                conversation_id: cid,
                                text: full_text,
                                error: None,
                            },
                        );
                    }
                }
                _ => {}
            }
        }

        let status = child.wait().await;
        if !saw_result {
            let mut err_text = String::new();
            if let Some(err_pipe) = stderr {
                let mut err_reader = BufReader::new(err_pipe).lines();
                while let Ok(Some(l)) = err_reader.next_line().await {
                    if !err_text.is_empty() {
                        err_text.push('\n');
                    }
                    err_text.push_str(&l);
                }
            }
            if let Ok(exit) = status {
                if !exit.success() {
                    let _ = app.emit(
                        "agy-event",
                        AgyEventPayload {
                            kind: "error".to_string(),
                            conversation_id: current_conv_id,
                            text: None,
                            error: Some(if err_text.is_empty() {
                                format!("agy salió con código {:?}", exit.code())
                            } else {
                                err_text
                            }),
                        },
                    );
                    return;
                }
            }
            let _ = app.emit(
                "agy-event",
                AgyEventPayload {
                    kind: "done".to_string(),
                    conversation_id: current_conv_id,
                    text: None,
                    error: None,
                },
            );
        }
    });

    Ok(())
}

import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.tsx'
import { hydratePersistentStore } from './utils/persistentStore.ts'

const ZENITH_PERSIST_KEYS = [
  'freenusa_settings_v1',
  'freenusa_agy_chat_v1',
  'zenith.notifDismissed.v1',
] as const

async function boot() {
  await hydratePersistentStore(ZENITH_PERSIST_KEYS)
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  )
}

void boot()

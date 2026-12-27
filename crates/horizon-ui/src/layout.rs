use crate::geom::Rect;
use taffy::prelude::*;

/// Computes a horizontal row of fixed-size items with uniform gap using Taffy Flexbox.
pub fn compute_row_rects(
    container: Rect,
    item_widths: &[f32],
    item_height: f32,
    gap: f32,
) -> Vec<Rect> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let children: Vec<NodeId> = item_widths
        .iter()
        .filter_map(|&w| {
            taffy
                .new_leaf(Style {
                    size: Size {
                        width: length(w),
                        height: length(item_height),
                    },
                    flex_shrink: 0.0,
                    ..Default::default()
                })
                .ok()
        })
        .collect();

    let Ok(root) = taffy.new_with_children(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::Center),
            justify_content: Some(JustifyContent::Center),
            gap: Size {
                width: length(gap),
                height: length(0.0_f32),
            },
            size: Size {
                width: length(container.w),
                height: length(container.h),
            },
            ..Default::default()
        },
        &children,
    ) else {
        return Vec::new();
    };

    if taffy
        .compute_layout(
            root,
            Size {
                width: AvailableSpace::Definite(container.w),
                height: AvailableSpace::Definite(container.h),
            },
        )
        .is_err()
    {
        return Vec::new();
    }

    children
        .into_iter()
        .filter_map(|id| {
            let l = taffy.layout(id).ok()?;
            Some(Rect::new(
                container.x + l.location.x,
                container.y + l.location.y,
                l.size.width,
                l.size.height,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_row_items_with_gap() {
        let rects = compute_row_rects(Rect::new(0.0, 0.0, 200.0, 60.0), &[40.0, 40.0, 40.0], 40.0, 10.0);
        assert_eq!(rects.len(), 3);
        // total width = 40*3 + 10*2 = 140 -> start x = 30
        assert!((rects[0].x - 30.0).abs() < 0.5);
        assert!((rects[1].x - 80.0).abs() < 0.5);
        assert!((rects[2].x - 130.0).abs() < 0.5);
        assert!((rects[0].y - 10.0).abs() < 0.5);
    }
}

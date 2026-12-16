use gpui::{
    BackdropBlur, BackdropFilter, Bounds, ContentMask, Corners, PrimitiveBatch, Quad, ScaledPixels,
    Scene, Style, StyleRefinement, Styled, point, px, size,
};
use refineable::Refineable;

fn scaled_bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<ScaledPixels> {
    Bounds {
        origin: point(ScaledPixels(x), ScaledPixels(y)),
        size: size(ScaledPixels(width), ScaledPixels(height)),
    }
}

fn test_quad(bounds: Bounds<ScaledPixels>, mask: ContentMask<ScaledPixels>) -> Quad {
    Quad {
        bounds,
        content_mask: mask,
        ..Default::default()
    }
}

#[test]
fn backdrop_blur_orders_after_dilated_background_and_before_panel_quad() {
    assert_eq!(std::mem::size_of::<BackdropBlur>(), 64);
    assert_eq!(std::mem::size_of::<BackdropBlur>() % 16, 0);

    let mut scene = Scene::default();
    let mask = ContentMask {
        bounds: scaled_bounds(0.0, 0.0, 1000.0, 1000.0),
    };

    // Background quad directly behind the panel.
    scene.insert_primitive(test_quad(scaled_bounds(100.0, 100.0, 200.0, 200.0), mask));
    // Nearby background quad outside panel bounds (150..250) but inside
    // dilated blur sampling margin (radius=20 => 2*radius=40 => 110..290).
    // Stacked twice so its order is strictly greater than the first quad.
    scene.insert_primitive(test_quad(scaled_bounds(260.0, 150.0, 50.0, 50.0), mask));
    scene.insert_primitive(test_quad(scaled_bounds(260.0, 150.0, 50.0, 50.0), mask));

    // Backdrop blur for a floating panel at 150..250.
    scene.insert_primitive(BackdropBlur {
        order: 0,
        blur_radius: ScaledPixels(20.0),
        saturation: 1.6,
        pad: 0,
        bounds: scaled_bounds(150.0, 150.0, 100.0, 100.0),
        corner_radii: Corners::all(ScaledPixels(12.0)),
        content_mask: mask,
    });

    // The panel's own translucent background quad.
    scene.insert_primitive(test_quad(scaled_bounds(150.0, 150.0, 100.0, 100.0), mask));

    scene.finish();

    assert_eq!(scene.backdrop_blurs.len(), 1);
    assert_eq!(scene.quads.len(), 4);

    let blur_order = scene.backdrop_blurs[0].order;
    let bg_direct_order = scene.quads[0].order;
    let bg_nearby_top_order = scene.quads[2].order;
    let panel_quad_order = scene.quads[3].order;

    assert!(
        bg_direct_order < blur_order,
        "direct background quad ({bg_direct_order}) must precede backdrop blur ({blur_order})"
    );
    assert!(
        bg_nearby_top_order < blur_order,
        "nearby dilated background quad ({bg_nearby_top_order}) must precede backdrop blur ({blur_order})"
    );
    assert!(
        blur_order <= panel_quad_order,
        "backdrop blur ({blur_order}) must precede panel quad ({panel_quad_order})"
    );

    let batches: Vec<_> = scene.batches().collect();
    assert_eq!(batches.len(), 3);
    assert!(matches!(batches[0], PrimitiveBatch::Quads(ref r) if *r == (0..3)));
    assert!(matches!(batches[1], PrimitiveBatch::BackdropBlurs(ref r) if *r == (0..1)));
    assert!(matches!(batches[2], PrimitiveBatch::Quads(ref r) if *r == (3..4)));

    scene.clear();
    assert!(scene.backdrop_blurs.is_empty());
}

#[test]
fn backdrop_blur_clipped_out_is_skipped() {
    let mut scene = Scene::default();
    let mask = ContentMask {
        bounds: scaled_bounds(0.0, 0.0, 100.0, 100.0),
    };
    scene.insert_primitive(BackdropBlur {
        order: 0,
        blur_radius: ScaledPixels(16.0),
        saturation: 1.4,
        pad: 0,
        bounds: scaled_bounds(200.0, 200.0, 50.0, 50.0),
        corner_radii: Corners::all(ScaledPixels(8.0)),
        content_mask: mask,
    });
    assert!(scene.backdrop_blurs.is_empty());
}

#[test]
fn styled_backdrop_filter_refines_style() {
    let mut style = Style::default();
    assert_eq!(style.backdrop_filter, None);

    let blur_refinement = StyleRefinement::default().backdrop_blur(px(12.0));
    style.refine(&blur_refinement);
    assert_eq!(
        style.backdrop_filter,
        Some(BackdropFilter {
            blur_radius: px(12.0),
            saturation: 1.0,
        })
    );

    let filter_refinement = StyleRefinement::default().backdrop_filter(px(24.0), 1.6);
    style.refine(&filter_refinement);
    assert_eq!(
        style.backdrop_filter,
        Some(BackdropFilter {
            blur_radius: px(24.0),
            saturation: 1.6,
        })
    );
}

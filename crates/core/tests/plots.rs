//! The figure model built by plotting commands.
mod common;
use common::{error, Session};
use rustlab_core::plot::Prim;

fn fig(src: &str) -> rustlab_core::plot::Figure {
    let mut s = Session::new();
    s.run(src);
    s.it.gfx.fig().clone()
}
fn texts(src: &str) -> Vec<String> {
    fig(src).render(800.0, 600.0).into_iter().filter_map(|p| match p { Prim::Text { s, .. } => Some(s), _ => None }).collect()
}

#[test]
fn every_kind_draws_inside_the_figure() {
    for src in [
        "plot(1:3)", "plot(1:3, [1 2 3; 4 5 6]', 'r--o')", "plot([1 NaN 3])", "plot(5, 5, 'x')", "plot([])", "scatter(1:3, 1:3, 40, 1:3, 'filled')", "bar([1 2; 3 4])", "bar([1 2; 3 4], 'stacked')", "barh(1:3)",
        "histogram([1 2 2 3])", "stairs(1:3)", "stem(1:3)", "area([1 2; 3 4])", "fill([0 1 1], [0 0 1], 'g')", "pie([1 2 3])", "errorbar(1:3, 1:3, [1 1 1])", "semilogy(1:3, [1 10 100])", "loglog([1 10], [1 10])",
        "surf(peaks(10))", "mesh(peaks(10))", "surfc(peaks(10))", "contour(peaks(10))", "contourf(peaks(10))", "pcolor(magic(4))", "imagesc(magic(4)); colorbar", "imshow(uint8(magic(4)))", "quiver([1 2], [1 2], [1 1], [0 1])",
        "plot3(1:3, 1:3, 1:3)", "polarplot(0:0.1:6, 0:0.1:6)", "fplot(@sin, [0 3])", "text(0.5, 0.5, 'x')", "xline(2); yline(3)", "sphere", "tiledlayout(1, 2); nexttile; plot(1:2); nexttile; bar(1:2)", "fimplicit(@(x, y) x.^2 + y.^2 - 4)",
        "plot([1 1], [1 1])", "plot(1e300 * [1 2])", "plot([Inf 1 2])", "surf(zeros(3))",
    ] {
        let f = fig(src);
        assert!(!f.axes.is_empty(), "{src}");
        for (w, h) in [(800.0, 600.0), (60.0, 40.0)] {
            for p in f.render(w, h) {
                let pts = match p {
                    Prim::Line { pts, .. } | Prim::Poly { pts, .. } => pts,
                    Prim::Text { x, y, .. } => vec![(x, y)],
                    Prim::Image { x, y, w, h, nx, ny, rgb } => {
                        assert_eq!(rgb.len(), nx * ny, "{src}");
                        vec![(x, y), (x + w, y + h)]
                    }
                };
                for (x, y) in pts {
                    assert!(x.is_finite() && y.is_finite() && x > -w * 2.0 && x < w * 3.0 && y > -h * 2.0 && y < h * 3.0, "{src}: ({x}, {y})");
                }
            }
        }
        assert!(f.to_svg(400.0, 300.0).ends_with("</svg>\n") || f.to_svg(400.0, 300.0).ends_with("</svg>"), "{src}");
    }
}
#[test]
fn labels_and_legend_are_drawn() {
    let t = texts("plot(1:3); hold on; plot(3:-1:1); title('T_1'); xlabel('\\alpha'); ylabel('Y'); legend('first', 'second')");
    for w in ["T₁", "α", "Y", "first", "second"] {
        assert!(t.iter().any(|s| s == w), "{w} missing from {t:?}");
    }
}
#[test]
fn hold_replace_and_limits() {
    assert_eq!(fig("plot(1:3); plot(1:3)").axes[0].items.len(), 1);
    assert_eq!(fig("plot(1:3); hold on; plot(1:3)").axes[0].items.len(), 2);
    assert_eq!(fig("plot(1:3); axis([0 5 -1 1])").axes[0].lim[..2], [Some((0.0, 5.0)), Some((-1.0, 1.0))]);
    assert_eq!(fig("subplot(2,2,1); subplot(2,2,4); subplot(2,2,1);").axes.len(), 2);
    let mut s = Session::new();
    s.run("h = plot(1:3); set(h, 'LineWidth', 3, 'YData', [5 6 7]); y = get(h, 'YData'); assert(isequal(y, 5:7)); figure; figure; close; assert(gcf == 2 || gcf == 1)");
    assert!(error("plot(1:3, 1:4)").msg.contains("same length"));
    assert!(error("plot(1:3, 'qq')").msg.contains("qq"));
    assert!(error("plot(1:3); saveas(gcf, '/tmp/x.gif')").msg.contains(".png"));
}

//! Execute the actual LayoutUpdated body with XAML-like property carriers.
//! Setters invalidate layout and may store double-valued API dimensions as
//! floats. Both exact and native-precision round trips must converge without
//! further property writes or drawing. A drawing that finds no character
//! rectangles yet is drawn again after frames, until a layout change makes
//! that drawing out of date.

#[cfg(not(windows))]
#[test]
fn ruby_layout_reaches_a_fixed_point() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let ruby = widgets
        .split_once("inline xaml::FrameworkElement WithRuby(")
        .unwrap()
        .1;
    let callback = ruby
        .split_once("block.LayoutUpdated(")
        .unwrap()
        .1
        .split_once("(auto&&, auto&&) {")
        .unwrap()
        .1
        .split_once("\n    });")
        .unwrap()
        .0;
    let stamp = ruby
        .split_once("    struct Stamp ")
        .unwrap()
        .1
        .split_once('\n')
        .unwrap()
        .0;
    let draw = widgets
        .split_once("inline bool DrawRuby(")
        .unwrap()
        .1
        .split_once("    for (auto const& range : ranges)")
        .unwrap()
        .0;
    let content_start = draw
        .find("block.ContentStart()")
        .expect("DrawRuby must initialize the TextBlock text view via ContentStart");
    let inlines = draw
        .find("block.Inlines()")
        .expect("DrawRuby inspects block.Inlines()");
    assert!(
        content_start < inlines,
        "block.ContentStart() must precede block.Inlines() so plain Text() blocks initialize their text view"
    );
    let code = r#"
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <functional>
#include <memory>
#include <string>
#include <vector>
namespace winrt { using hstring = std::string; }
namespace xaml {
    enum class LineStackingStrategy { MaxHeight, BlockLineHeight };
    enum class Visibility { Visible, Collapsed };
    struct Thickness { double Left = 0, Top = 0, Right = 0, Bottom = 0; };
}
struct FontWeight { uint16_t Weight = 400; };
struct FontFamily {
    std::string source;
    explicit operator bool() const { return !source.empty(); }
    winrt::hstring Source() const { return source; }
};
struct State {
    std::string text = "plain", annotations, family;
    double size = 26, height = 0, width = 400, actualHeight = 32;
    uint16_t weight = 400;
    xaml::Thickness margin{1, 2, 3, 4};
    xaml::LineStackingStrategy strategy = xaml::LineStackingStrategy::MaxHeight;
    int writes = 0, draws = 0, unready = 0;
    bool mounted = true, visible = true, nativeFloats = false;
    double stored(double value) const { return nativeFloats ? static_cast<float>(value) : value; }
};
struct Block {
    State* state;
    explicit operator bool() const { return state->mounted; }
    bool IsLoaded() const { return state->mounted; }
    xaml::Visibility Visibility() const {
        return state->visible ? xaml::Visibility::Visible : xaml::Visibility::Collapsed;
    }
    auto Text() const { return state->text; }
    double FontSize() const { return state->size; }
    auto FontWeight() const -> ::FontWeight { return {state->weight}; }
    auto FontFamily() const -> ::FontFamily { return {state->family}; }
    double ActualWidth() const { return state->width; }
    double ActualHeight() const { return state->actualHeight; }
    auto LineStackingStrategy() const { return state->strategy; }
    void LineStackingStrategy(xaml::LineStackingStrategy value) { state->strategy = value; ++state->writes; }
    double LineHeight() const { return state->height; }
    void LineHeight(double value) { state->height = state->stored(value); ++state->writes; }
    auto Margin() const { return state->margin; }
    void Margin(xaml::Thickness value) { value.Top = state->stored(value.Top); state->margin = value; ++state->writes; }
};
"#;
    let code = format!("{code}\n{}", r#"
struct Weak { State* state; Block get() const { return {state}; } };
std::vector<int> RubySourceRanges(std::string, std::string, std::string ruby, bool) {
    return ruby.empty() || ruby == "[]" ? std::vector<int>{} : std::vector<int>{1};
}
bool DrawRuby(Block block, int, std::vector<int> const&, int) {
    ++block.state->draws;
    if (block.state->unready == 0) return true;
    --block.state->unready;
    return false;
}
struct RubyRetry { std::function<bool()> draw; };
void DrawRubyAfterFrames(std::shared_ptr<RubyRetry> const& retry, std::function<bool()> draw) { retry->draw = std::move(draw); }
void check(bool nativeFloats) {
    State state;
    state.nativeFloats = nativeFloats;
    auto weak = Weak{&state}, target = weak;
    auto ranges = std::make_shared<std::vector<int>>();
    std::function<std::string()> original = [&] { return state.text; };
    auto source = [&] { return state.annotations; };
    bool markdown = false;
    auto originalStrategy = state.strategy;
    auto originalMargin = state.margin;
    auto minimum = std::make_shared<double>(0);
    auto revision = std::make_shared<std::uint64_t>(0);
    auto retry = std::make_shared<RubyRetry>();
    int layer = 0, play = 0;
    struct Stamp STAMP
    auto stamp = std::make_shared<Stamp>();
    auto update = [&] { CALLBACK };
    auto settle = [&] {
        // A changed geometry may need another pass, but must converge.
        bool stable = false;
        for (int pass = 0; pass < 8; ++pass) {
            int writes = state.writes, draws = state.draws;
            update();
            if (writes == state.writes && draws == state.draws) { stable = true; break; }
        }
        assert(stable);
        int writes = state.writes, draws = state.draws;
        for (int pass = 0; pass < 100; ++pass) update();
        assert(state.writes == writes && state.draws == draws);
    };
    for (auto content : {"", "plain", "漢字", "line\nwrap"}) {
        state.text = content;
        for (auto annotations : {"", "[]", "[[0,2,\"reading\"]]", ""}) {
            state.annotations = annotations;
            *ranges = RubySourceRanges(state.text, state.text, state.annotations, false);
            ++*revision;
            for (double size : {21.0, 26.0, 26.125, 31.99999, 32.0, 26.0}) {
                state.size = size;
                settle();
                bool annotated = !ranges->empty();
                assert(state.strategy == (annotated ? xaml::LineStackingStrategy::BlockLineHeight : originalStrategy));
                assert(static_cast<float>(state.height) == static_cast<float>(annotated ? size * 1.65 : *minimum));
                assert(static_cast<float>(state.margin.Top) == static_cast<float>(originalMargin.Top + (annotated ? size * 0.55 : 0)));
                assert(state.margin.Left == 1 && state.margin.Right == 3 && state.margin.Bottom == 4);
            }
            state.width = 180;
            state.actualHeight = 96;
            settle();
        }
    }
    // Not laid out yet: no layout pass comes, the frames after draw again.
    state.text = "late";
    state.unready = 2;
    settle();
    assert(retry->draw);
    int draws = state.draws;
    assert(!retry->draw() && retry->draw() && state.draws == draws + 2);
    // A layout change after a failed drawing: the old retry is done, the
    // pass draws for itself.
    state.unready = 1;
    state.text = "later";
    settle();
    draws = state.draws;
    state.width = 240;
    settle();
    assert(state.draws == draws + 1);
    assert(retry->draw());
    // A font-weight change likewise retires an earlier retry.
    state.unready = 1;
    state.text = "weighted";
    settle();
    draws = state.draws;
    state.weight = 700;
    settle();
    assert(state.draws == draws + 1);
    assert(retry->draw());
    // A font-family change likewise retires an earlier retry and converges.
    state.unready = 1;
    state.text = "styled";
    settle();
    draws = state.draws;
    state.family = "Noto Serif";
    settle();
    assert(state.draws == draws + 1);
    assert(retry->draw());
    retry->draw = nullptr;
    *minimum = 80;
    state.annotations = "reading";
    *ranges = {1};
    ++*revision;
    settle();
    assert(state.height == 80);
    state.visible = false;
    state.text = "collapsed";
    {
        int writes = state.writes, draws = state.draws;
        update();
        assert(state.writes == writes && state.draws == draws);
    }
    state.visible = true;
    settle();
    state.mounted = false;
    state.text = "unmounted";
    settle();
}
int main() { check(false); check(true); }
"#.replace("STAMP", stamp).replace("CALLBACK", callback));
    let dir = std::env::temp_dir().join(format!("bern-ruby-layout-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("layout.cpp");
    let binary = dir.join("layout");
    std::fs::write(&source, code).unwrap();
    let compiled = std::process::Command::new("c++")
        .args(["-std=c++20", "-Wall", "-Wextra", "-Werror"])
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let result = std::process::Command::new(binary).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

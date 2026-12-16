// Display-dependent test, run from the terminal outside the installed bundle.
use super::*;
unsafe extern "C" {
    fn bm_test_window(pinned: i32) -> i32;
    fn bm_test_spaces();
}
pub fn run(cx: &mut Context<Music>) {
    if std::env::args().any(|a| a == "--inspect-spaces") {
        unsafe { bm_test_spaces() };
        cx.spawn(async move |weak, cx| {
            Timer::after(Duration::from_millis(300)).await;
            weak.update(cx, |app, cx| app.act(Act::Control(29), cx))
                .unwrap();
        })
        .detach();
        return;
    }
    if std::env::args().any(|a| a == "--inspect-ui") {
        if std::env::var_os("BM_CHECK_CONTRAST").is_some() {
            unsafe extern "C" {
                fn bm_contrast();
            }
            cx.spawn(async move |weak, cx| {
                weak.update(cx, |this, cx| this.act(Act::Control(16), cx))
                    .unwrap();
                Timer::after(Duration::from_millis(600)).await;
                unsafe { bm_contrast() };
            })
            .detach();
        }
        return;
    }
    cx.spawn(async move |weak, cx| {
        weak.update(cx, |app, _| {
            app.state.pinned = false;
            app.state.mini_pinned = true;
            app.sync_pin();
        })
        .unwrap();
        for (code, w, h, style, pinned) in [
            (8, 320., 180., 2, true),
            (16, 540., 590., 1, false),
            (15, 1080., 704., 0, false),
            (16, 540., 590., 3, false),
            (8, 320., 180., 2, true),
            (17, 320., 180., 2, false),
            (16, 540., 590., 2, false),
            (8, 320., 180., 2, false),
            (29, 320., 180., 2, true),
            (15, 1080., 704., 2, false),
        ] {
            Timer::after(Duration::from_millis(400)).await;
            weak.update(cx, |app, cx| {
                if code == 29 {
                    app.act(Act::Control(18), cx);
                }
                app.act(Act::Material(style), cx);
                app.act(Act::Control(code), cx);
            })
            .unwrap();
            Timer::after(Duration::from_millis(820)).await;
            let (size, small) = weak.update(cx, |app, _| (app.viewport, app.small)).unwrap();
            eprintln!("GPUI {:?} expected {:?}, mini {}", size, (w, h), small);
            if size != (w, h)
                || small != (h == 180.)
                || unsafe { bm_test_window(pinned as i32) } == 0
            {
                std::process::exit(1)
            }
        }
        std::process::exit(0);
    })
    .detach();
}

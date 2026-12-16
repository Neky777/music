use crate::{Stream, model::*};
use serde_json::json;

#[test]
fn lrc_multiple_times_and_global_offset() {
    let l = lines("[ar:Artist]\n[01:30.20][00:04.00]Куплет\n[00:16.75]Припев\n[offset:250]");
    assert_eq!(
        l,
        vec![
            (Some(3.75), "Куплет".into()),
            (Some(16.5), "Припев".into()),
            (Some(89.95), "Куплет".into())
        ]
    );
}
#[test]
fn plain_lyrics() {
    assert_eq!(lines("строка\n\n[Куплет]")[1], (None, "[Куплет]".into()));
}
#[test]
fn nested_tracks_keep_original_delete_offsets() {
    let v = json!([{"id":"8"},{"track":{"id":14,"title":"A","artists":[{"name":"B","id":32}],"albums":[{"id":777,"title":"C"}]}}]);
    let tracks = rows(&v, Kind::Track);
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].index, 1);
    assert_eq!(tracks[0].album_row().id, "777");
    assert_eq!(tracks[0].artist_row().id, "32");
}
#[test]
fn playlist_id_is_scoped_to_owner() {
    let a = Item::read(
        &json!({"playlist":{"owner":{"uid":"10"},"kind":3,"title":"A"}}),
        Kind::Playlist,
    )
    .unwrap();
    let b = Item::read(
        &json!({"owner":{"uid":11},"kind":3,"title":"B"}),
        Kind::Playlist,
    )
    .unwrap();
    assert_ne!(a.key(), b.key());
}
#[test]
fn media_hints() {
    for (label, mime) in [
        ("FLAC-MP4", "audio/mp4"),
        ("FLAC", "audio/flac"),
        ("MP3 · 320", "audio/mpeg"),
    ] {
        let stream = Stream {
            label: label.into(),
            url: "https://example.invalid/".into(),
        };
        assert_eq!(stream.mime(), mime);
    }
}
#[test]
fn session_contains_no_audio_location_or_credentials() {
    let s = serde_json::to_string(&State::default()).unwrap();
    assert!(!s.contains("token"));
    assert!(!s.contains("http"));
    let original: State = serde_json::from_str(&s).unwrap();
    assert_eq!(original.volume, 0.8);
}
#[test]
fn formatted_position() {
    assert_eq!(clock(1.99), "0:01");
    assert_eq!(clock(600.3), "10:00");
    assert_eq!(clock(f64::NAN), "0:00");
}

#[test]
fn sliders_clamp_mouse_capture_outside_track() {
    use crate::appearance::{Adjustment, Parameter};
    let a = Adjustment {
        parameter: Parameter::Volume,
        left: 55.,
        width: 120.,
    };
    assert_eq!(a.ratio(-10.), 0.);
    assert_eq!(a.ratio(55.), 0.);
    assert_eq!(a.ratio(115.), 0.5);
    assert_eq!(a.ratio(180.), 1.);
}
#[test]
fn older_sessions_and_appearance_settings() {
    use crate::appearance::{COLORS, Finish};
    let old: State = serde_json::from_str(r#"{"volume":0.31}"#).unwrap();
    assert!(!old.expanded);
    assert_eq!(old.volume, 0.31);
    let style = Finish {
        mode: 3,
        accent: 5,
        transparency: 0.45,
    };
    let data = serde_json::to_vec(&style).unwrap();
    let restored: Finish = serde_json::from_slice(&data).unwrap();
    assert_eq!(restored.effective_mode(false, true), 3);
    assert_eq!(restored.effective_mode(true, true), 0);
    assert_eq!(restored.effective_mode(false, false), 1);
    assert_eq!(restored.color(), COLORS[5]);
    assert_eq!(restored.background(0x303030, false).a, 1.);
    assert!((restored.background(0x303030, true).a - 0.55).abs() < 0.005);
}

#[test]
fn mini_and_main_window_pin_independently() {
    let mut state: State = serde_json::from_str(r#"{"pinned":false}"#).unwrap();
    assert!(!state.pin_for(false));
    assert!(state.pin_for(true));
    state.toggle_pin(true);
    assert!(!state.pin_for(false));
    assert!(!state.pin_for(true));
    state.toggle_pin(false);
    let restored: State = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
    assert!(restored.pin_for(false));
    assert!(!restored.pin_for(true));
}

fn tracks(ids: &[&str]) -> Vec<Row> {
    ids.iter()
        .enumerate()
        .map(|(index, id)| {
            std::sync::Arc::new(Item {
                id: id.to_string(),
                index,
                ..Default::default()
            })
        })
        .collect()
}
fn sequence(state: &State) -> Vec<usize> {
    state.queue.iter().map(|x| x.index).collect()
}

#[test]
fn shuffle_keeps_progress_and_restores_duplicate_occurrences_after_restart() {
    for _ in 0..32 {
        let mut s = State {
            queue: tracks(&["x", "y", "y", "z", "x", "k", "q"]),
            at: 2,
            pos: 42.,
            ..Default::default()
        };
        s.toggle_shuffle();
        assert_eq!(&sequence(&s)[..3], &[0, 1, 2]);
        assert_ne!(sequence(&s), vec![0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(s.pos, 42.);
        s.at += 1;
        let selected = s.queue[s.at].index;
        let mut restored: State = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        restored.toggle_shuffle();
        assert_eq!(restored.at, selected);
        assert_eq!(sequence(&restored), vec![0, 1, 2, 3, 4, 5, 6]);
    }
}

#[test]
fn shuffle_keeps_explicit_queue_edits() {
    let mut s = State {
        queue: tracks(&["a", "b", "c", "d"]),
        at: 1,
        ..Default::default()
    };
    s.toggle_shuffle();
    assert_eq!(sequence(&s), vec![0, 1, 3, 2]);
    s.insert_track(tracks(&["next"]).remove(0), true);
    assert_eq!(s.queue[s.at + 1].id, "next");
    s.insert_track(tracks(&["end"]).remove(0), false);
    s.remove_track(0);
    s.swap_tracks(0, 1);
    assert_eq!(s.queue[s.at].id, "b");
    s.toggle_shuffle();
    assert_eq!(s.at, 0);
    assert_eq!(
        s.queue.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        vec!["b", "next", "c", "d", "end"]
    );
}

#[test]
fn shuffle_wave_cursor_stays_at_service_tail_and_handles_trimming() {
    let mut s = State::default();
    s.toggle_shuffle();
    s.replace_queue(tracks(&["a", "b", "c"]), 0);
    s.append_batch(tracks(&["d", "e"]));
    assert_eq!(s.last_source().unwrap().id, "e");
    s.at = 2;
    s.trim_history(2);
    s.toggle_shuffle();
    assert_eq!(
        s.queue.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        vec!["b", "d", "e"]
    );
    s.toggle_shuffle();
    s.clear_upcoming();
    s.toggle_shuffle();
    assert_eq!(s.queue.len(), 1);
    assert_eq!(s.queue[0].id, "b");
}

#[test]
fn shuffle_a_new_album_starts_with_explicit_selection() {
    let mut s = State::default();
    s.toggle_shuffle();
    s.replace_queue(tracks(&["a", "b", "c", "d"]), 3);
    assert_eq!(s.at, 0);
    assert_eq!(s.queue[0].id, "d");
    s.toggle_shuffle();
    assert_eq!(s.at, 3);
    assert_eq!(sequence(&s), vec![0, 1, 2, 3]);
}

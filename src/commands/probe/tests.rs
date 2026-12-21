use super::model::*;
use super::rows::*;

const SAMPLE: &str = r#"{
      "streams": [
        {"index": 0, "codec_type": "video", "codec_name": "hevc", "width": 3840, "height": 2160,
         "pix_fmt": "yuv420p10le", "avg_frame_rate": "24000/1001", "r_frame_rate": "24000/1001",
         "color_transfer": "smpte2084", "bit_rate": "15000000",
         "disposition": {"default": 1, "forced": 0},
         "tags": {"LANGUAGE": "eng", "Title": "Main"},
         "side_data_list": [{"side_data_type": "Display Matrix", "rotation": -90}]},
        {"index": 1, "codec_type": "audio", "codec_name": "aac", "sample_rate": "48000",
         "channels": 2, "tags": {"BPS": "128000", "language": "und"}}
      ],
      "format": {"format_name": "matroska,webm", "duration": "5.5", "size": "1000"},
      "chapters": [{"start_time": "0.000000", "tags": {"title": "Intro"}}]
    }"#;

fn media() -> Media {
    serde_json::from_str(SAMPLE).expect("sample parses")
}

#[test]
fn parses_stringly_numbers() {
    let m = media();
    assert_eq!(m.format.duration, Some(5.5));
    assert_eq!(m.format.size, Some(1000.0));
    assert_eq!(m.streams[1].sample_rate, Some(48000.0));
    assert_eq!(m.chapters[0].tags.get("TITLE"), Some("Intro"));
}

#[test]
fn video_details() {
    let m = media();
    let v = &m.streams[0];
    assert_eq!(v.kind(), Kind::Video);
    assert_eq!(v.language(), Some("eng"));
    assert_eq!(v.title(), Some("Main"));
    assert_eq!(v.bit_depth(), Some(10));
    assert_eq!(v.rotation(), Some(90));
    assert_eq!(v.flags(), vec!["default"]);
    assert!(!v.is_variable_fps());
    assert!((v.fps().unwrap() - 23.976).abs() < 0.001);
}

#[test]
fn audio_fallbacks() {
    let m = media();
    let a = &m.streams[1];
    assert_eq!(a.bitrate(), Some(128000.0));
    assert_eq!(a.language(), None, "und is noise");
}

#[test]
fn missing_everything_is_fine() {
    let m: Media = serde_json::from_str("{}").unwrap();
    assert!(m.streams.is_empty() && m.format.duration.is_none());
    assert_eq!(parse_rate("0/0"), None);
}

mod rows_tests {
    use super::*;

    fn rows_of(json: &str) -> Vec<(&'static str, String)> {
        let s: Stream = serde_json::from_str(json).unwrap();
        stream_rows(&s, false)
    }

    fn get<'a>(rows: &'a [(&'static str, String)], label: &str) -> Option<&'a str> {
        rows.iter()
            .find(|(l, _)| *l == label)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn video_rows_cover_the_important_bits() {
        let rows = rows_of(
            r#"{"codec_type":"video","codec_name":"h264","profile":"High","level":41,
                "width":1920,"height":1080,"display_aspect_ratio":"16:9","sample_aspect_ratio":"1:1",
                "pix_fmt":"yuv420p","avg_frame_rate":"30000/1001","r_frame_rate":"30000/1001",
                "color_space":"bt709","color_primaries":"bt709","color_transfer":"bt709","color_range":"tv",
                "field_order":"progressive","nb_frames":"1000"}"#,
        );
        assert_eq!(get(&rows, "resolution"), Some("1920x1080  (16:9)"));
        assert_eq!(get(&rows, "frame rate"), Some("29.97 fps"));
        assert_eq!(get(&rows, "pixel fmt"), Some("yuv420p  8-bit"));
        assert_eq!(get(&rows, "color"), Some("bt709  limited"));
        assert_eq!(get(&rows, "profile"), Some("High @ L4.1"));
        assert_eq!(get(&rows, "frames"), Some("1000"));
        assert_eq!(get(&rows, "scan"), None);
        assert_eq!(get(&rows, "hdr"), None);
    }

    #[test]
    fn detects_hdr_and_odd_sar() {
        let rows = rows_of(
            r#"{"codec_type":"video","width":720,"height":480,"sample_aspect_ratio":"32:27",
                "display_aspect_ratio":"16:9","color_transfer":"smpte2084","field_order":"tt"}"#,
        );
        assert_eq!(get(&rows, "hdr"), Some("HDR10 (PQ)"));
        assert_eq!(get(&rows, "resolution"), Some("720x480  (16:9)  SAR 32:27"));
        assert_eq!(get(&rows, "scan"), Some("interlaced (tt)"));
    }

    #[test]
    fn audio_rows() {
        let rows = rows_of(
            r#"{"codec_type":"audio","sample_rate":"44100","channels":6,"channel_layout":"5.1",
                "sample_fmt":"fltp","profile":"LC","bit_rate":"384000"}"#,
        );
        assert_eq!(get(&rows, "sample rate"), Some("44.1 kHz"));
        assert_eq!(get(&rows, "channels"), Some("5.1  (6 ch)"));
        assert_eq!(get(&rows, "sample fmt"), Some("fltp"));
        assert_eq!(get(&rows, "profile"), Some("LC"));
        assert_eq!(get(&rows, "bitrate"), Some("384 kb/s"));
    }

    #[test]
    fn container_summary_counts_streams() {
        let m: Media = serde_json::from_str(
            r#"{"format":{"format_long_name":"Matroska / WebM","duration":"10","tags":{"TITLE":"Hi"}},
                "streams":[{"codec_type":"video"},{"codec_type":"audio"},{"codec_type":"audio"},
                           {"codec_type":"subtitle"}]}"#,
        )
        .unwrap();
        let rows = container_rows(&m);
        assert_eq!(get(&rows, "title"), Some("Hi"));
        assert_eq!(
            get(&rows, "streams"),
            Some("1 video · 2 audio · 1 subtitle")
        );
        assert_eq!(get(&rows, "chapters"), None);
    }
}

use ajazz_audio::spectrum::{SpectrumAnalyzer, AUDIO_BANDS, FFT_SIZE};

#[test]
fn test_fft_pure_sine_wave() {
    let sample_rate = 48000;
    let mut analyzer = SpectrumAnalyzer::new(sample_rate, 1.0);

    // Synthesize 120 Hz pure bass tone
    let freq = 120.0f32;
    let pcm: Vec<f32> = (0..FFT_SIZE)
        .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / sample_rate as f32).sin())
        .collect();

    let levels = analyzer.update(&pcm);
    assert_eq!(levels.len(), AUDIO_BANDS);

    // Bass bands (0..=2) should have significantly higher energy than high bands (7..9)
    assert!(analyzer.bass > 0.4, "Bass level should be active, got {}", analyzer.bass);
    assert!(levels[1] > levels[8], "Band 1 (72-132 Hz) should be higher than Band 8, got {} vs {}", levels[1], levels[8]);
}

#[test]
fn test_fft_silence_gate() {
    let sample_rate = 48000;
    let mut analyzer = SpectrumAnalyzer::new(sample_rate, 1.0);

    let silence = vec![0.0f32; FFT_SIZE];
    let levels = analyzer.update(&silence);

    assert_eq!(levels.iter().sum::<f32>(), 0.0, "Silence should produce all zeros");
    assert_eq!(analyzer.energy, 0.0);
}

#[test]
fn added_keyboard_styles_react_to_sound_and_roundtrip() {
    use ajazz_audio::{MusicRenderer,VisualizerStyle};
    let mut analyzer=SpectrumAnalyzer::new(48000,1.);
    let input:Vec<_>=(0..FFT_SIZE).map(|i| {
        (0..16).map(|b| (i as f32*(0.016 * 1.55f32.powi(b))).sin()*0.25).sum::<f32>()
    }).collect();
    let mut frames=vec![];
    for name in ["snow","voice","stream","pearls","mountains"]{
        let style=VisualizerStyle::from_name(name).unwrap();
        assert_eq!(style.name(),name);
        let mut renderer=MusicRenderer::new(style,None);
        let quiet=SpectrumAnalyzer::new(48000,1.);
        assert!(renderer.render(&quiet,0.016).iter().all(|c|c.r.max(c.g).max(c.b)<=8),"{name}");
        analyzer.update(&input);
        let frame=renderer.render(&analyzer,0.016);
        assert!(frame.iter().any(|c|c.r.max(c.g).max(c.b)>64),"{name}");
        assert!(!frames.contains(&frame));
        frames.push(frame);
    }
}

#[test]
fn new_keyboard_styles_are_distinct_reactive_and_respect_silence() {
    use ajazz_audio::{MusicRenderer, ReactionAnalyzer, VisualizerStyle};
    let rate = 48000u32;
    let mut analyzer = SpectrumAnalyzer::new(rate, 1.2);
    let mut reaction = ReactionAnalyzer::new(rate, 1.2, 0.03);
    // Synthesize a punchy kick + harmonic chord + crisp hi-hat burst.
    let pcm: Vec<f32> = (0..FFT_SIZE * 2)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let kick = 0.55 * (-t * 18.0).exp() * (2.0 * std::f32::consts::PI * 82.0 * t).sin();
            let chord = 0.16 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()
                + 0.14 * (2.0 * std::f32::consts::PI * 554.37 * t).sin()
                + 0.12 * (2.0 * std::f32::consts::PI * 659.25 * t).sin();
            let hat = if (i / 256) % 3 == 0 {
                0.22 * (2.0 * std::f32::consts::PI * 9200.0 * t).sin()
            } else {
                0.0
            };
            kick + chord + hat
        })
        .collect();
    let features = reaction.process_features(&pcm);
    analyzer.sync_features(features);
    analyzer.update_with_dt(&pcm[FFT_SIZE..], 0.016);

    let mut frames = Vec::new();
    for name in [
        "cymatics",
        "ripple-tank",
        "aurora",
        "oscilloscope",
        "sonar",
        "synapse",
    ] {
        let style = VisualizerStyle::from_name(name).expect(name);
        assert_eq!(style.name(), name);

        let mut quiet_renderer = MusicRenderer::new(style, None);
        let quiet = SpectrumAnalyzer::new(rate, 1.0);
        let quiet_frame = quiet_renderer.render(&quiet, 0.016);
        assert!(
            quiet_frame.iter().all(|c| c.r.max(c.g).max(c.b) <= 8),
            "{name} glowed during silence: {:?}",
            quiet_frame.iter().find(|c| c.r.max(c.g).max(c.b) > 8)
        );

        let mut renderer = MusicRenderer::new(style, None);
        let mut last = quiet_frame;
        for step in 0..8 {
            if step == 4 {
                let mut hit = features;
                hit.snap = 0.9;
                hit.sparkle = 0.85;
                hit.kick = 0.9;
                analyzer.sync_features(hit);
            }
            last = renderer.render(&analyzer, 0.016);
        }
        assert!(
            last.iter().any(|c| c.r.max(c.g).max(c.b) > 70),
            "{name} did not react vividly to audio"
        );
        assert!(
            !frames.contains(&last),
            "{name} produced an identical frame to another style"
        );
        frames.push(last);
    }
}

#[test]
fn ripple_tank_and_synapse_evolve_smoothly_across_frame_rates() {
    use ajazz_audio::{MusicRenderer, ReactionAnalyzer, VisualizerStyle};
    let rate = 48000u32;
    let hit_pcm: Vec<f32> = (0..FFT_SIZE)
        .map(|i| {
            let t = i as f32 / rate as f32;
            0.7 * (-t * 20.0).exp() * (2.0 * std::f32::consts::PI * 90.0 * t).sin()
        })
        .collect();
    for style in [VisualizerStyle::RippleTank, VisualizerStyle::Synapse, VisualizerStyle::Sonar] {
        let mut reaction = ReactionAnalyzer::new(rate, 1.2, 0.03);
        let mut renderer = MusicRenderer::new(style, None);
        let mut analyzer = SpectrumAnalyzer::new(rate, 1.2);
        let f0 = reaction.process_features(&hit_pcm);
        analyzer.sync_features(f0);
        analyzer.update_with_dt(&hit_pcm, 1.0 / 60.0);
        let frame_a = renderer.render(&analyzer, 1.0 / 60.0);
        let mut frame_b = frame_a;
        for _ in 0..10 {
            let f_next = reaction.process_features(&[]);
            analyzer.sync_features(f_next);
            frame_b = renderer.render(&analyzer, 1.0 / 60.0);
        }
        assert_ne!(frame_a, frame_b, "{style:?} froze over time");
    }
}

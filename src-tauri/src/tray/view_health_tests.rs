//! SPEC-0007 AC-16 (CPU and cause lines), AC-17 (forced levels) and SPEC-0008 AC-13 (forecast
//! suffix). A child of `view_tests`, sharing its builders.

use super::*;

// --- SPEC-0007 AC-17 on the tray ---

#[test]
fn forced_levels() {
    let p = snapshot(
        Instant::now(),
        vec![app(
            "com.google.chrome",
            "Google Chrome",
            1,
            61 * GIB / 10,
            3.0,
        )],
    );
    let forced = ok_report().forced(Level::Critical, Some(&p));
    let v = view(&ok_sample(), &forced, DisplayMode::B, PT);
    assert_eq!((v.level, v.glyph), (Level::Critical, Glyph::Critical));
    assert_eq!(v.title_text(), Some("Crítico"));
    assert_eq!(
        v.tooltip.lines().nth(1),
        Some("Pouca memória: Google Chrome usa 6,1 GB")
    );
    // Forced OK on a disk-low Mac: template glyph with the badge, real disk line.
    let (low, r) = disk_low(14 * GB, 12 * GB);
    let v = view(&low, &r.forced(Level::Ok, None), DisplayMode::B, EN);
    assert_eq!(
        (v.level, v.glyph, v.disk_badge, v.title),
        (Level::Ok, Glyph::Ok, true, None)
    );
    assert!(v.tooltip.ends_with("\nDisk: 14 GB free"), "{}", v.tooltip);
}

#[test]
fn tooltips_have_at_most_four_lines() {
    let (s, r) = strained();
    let mut r = r;
    r.forecast = Some(Forecast {
        days: 3,
        decline_per_day: GB,
    });
    for locale in [PT, EN] {
        for shown in [
            r.clone(),
            r.forced(Level::Ok, None),
            r.forced(Level::Critical, None),
        ] {
            let v = view(&s, &shown, DisplayMode::B, locale);
            assert!(v.tooltip.lines().count() <= 4, "{}", v.tooltip);
        }
    }
}

// --- SPEC-0007 AC-16 ---

#[test]
fn cpu_reason_lines() {
    let xcode = app_culprit(&app("com.apple.dt.xcode", "Xcode", 1, GIB, 80.0));
    let busy = report(
        Level::Strained,
        StorageLevel::Ok,
        vec![reason(ReasonKind::CpuBusy, Severity::Strained, vec![xcode])],
    );
    let pt = view(&ok_sample(), &busy, DisplayMode::A, PT);
    assert_eq!(
        pt.tooltip.lines().nth(1),
        Some("Processador muito ocupado: Xcode")
    );
    assert_eq!(pt.a11y_label, "Breathbar: Pesado — processador ocupado");
    let en = view(&ok_sample(), &busy, DisplayMode::A, EN);
    assert_eq!(
        en.tooltip.lines().nth(1),
        Some("Processor very busy: Xcode")
    );
    assert_eq!(en.a11y_label, "Breathbar: Under strain — busy processor");
    let docker = app_culprit(&app("com.docker.docker", "Docker", 2, GIB, 9.0));
    let kind = ReasonKind::CpuRunaway {
        key: "com.docker.docker".into(),
    };
    let run = report(
        Level::Strained,
        StorageLevel::Ok,
        vec![reason(kind, Severity::Strained, vec![docker])],
    );
    assert_eq!(
        view(&ok_sample(), &run, DisplayMode::A, PT)
            .tooltip
            .lines()
            .nth(1),
        Some("Docker usa o processador em segundo plano")
    );
    assert_eq!(
        view(&ok_sample(), &run, DisplayMode::A, EN)
            .tooltip
            .lines()
            .nth(1),
        Some("Docker is using the processor in the background")
    );
    let bare = report(
        Level::Strained,
        StorageLevel::Ok,
        vec![reason(ReasonKind::CpuBusy, Severity::Strained, vec![])],
    );
    assert_eq!(
        view(&ok_sample(), &bare, DisplayMode::A, EN)
            .tooltip
            .lines()
            .nth(1),
        Some("Processor very busy")
    );
}

#[test]
fn system_culprit_with_probable_cause() {
    let system = Culprit {
        key: CulpritKey::System,
        name: String::new(),
        memory_bytes: 34 * GIB / 10,
        cpu_pct: 0.0,
        cause: Some(Cause {
            id: CauseId::Spotlight,
            certainty: Certainty::Probable,
        }),
    };
    let r = memory(Severity::Strained, Some(system.clone()));
    assert_eq!(
        view(&ok_sample(), &r, DisplayMode::A, PT)
            .tooltip
            .lines()
            .nth(1),
        Some("Pouca memória: Provavelmente: Indexação do Spotlight (temporário) usa 3,4 GB")
    );
    assert_eq!(
        view(&ok_sample(), &r, DisplayMode::A, EN)
            .tooltip
            .lines()
            .nth(1),
        Some("Low memory: Probably: Spotlight indexing (temporary) uses 3.4 GB")
    );
    #[cfg(target_os = "macos")]
    let plain = Culprit {
        cause: None,
        ..system.clone()
    };
    #[cfg(target_os = "macos")]
    assert_eq!(culprit_name(&plain, PT, catalog()), "macOS (sistema)");
    #[cfg(target_os = "macos")]
    assert_eq!(culprit_name(&plain, EN, catalog()), "macOS (system)");
    let measured = Culprit {
        cause: Some(Cause {
            id: CauseId::Photos,
            certainty: Certainty::Measured,
        }),
        ..system
    };
    assert_eq!(
        culprit_name(&measured, EN, catalog()),
        "Photos analysing the library (temporary)"
    );
}

#[test]
fn info_top_reason_falls_back() {
    let r = report(
        Level::Strained,
        StorageLevel::Ok,
        vec![reason(ReasonKind::Warm, Severity::Info, vec![])],
    );
    let v = view(&ok_sample(), &r, DisplayMode::B, PT);
    assert_eq!(
        v.tooltip,
        "Breathbar — Pesado\nDisco: 210 GB livres\nClique para ver detalhes"
    );
    assert_eq!(
        (v.title_text(), v.a11y_label.as_str()),
        (Some("Pesado"), "Breathbar: Pesado")
    );
}

// --- SPEC-0008 AC-13 ---

fn with_forecast(mut r: HealthReport, days: u32) -> HealthReport {
    r.forecast = Some(Forecast {
        days,
        decline_per_day: 2 * GB,
    });
    r
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn tooltip_forecast_suffix() {
    let (s, r) = strained();
    let s = Sample {
        disk: Some(disk(38 * GB, 30 * GB)),
        ..s
    };
    let pt = view(&s, &with_forecast(r.clone(), 8), DisplayMode::A, PT);
    assert_eq!(
        pt.tooltip.lines().nth(2),
        Some("Disco: 38 GB livres — enche em ~8 dias")
    );
    let en = view(&s, &with_forecast(r.clone(), 8), DisplayMode::A, EN);
    assert_eq!(
        en.tooltip.lines().nth(2),
        Some("Disk: 38 GB free — full in ~8 days")
    );
    let one = view(&s, &with_forecast(r.clone(), 1), DisplayMode::A, PT);
    assert_eq!(
        one.tooltip.lines().nth(2),
        Some("Disco: 38 GB livres — enche em ~1 dia")
    );
    let en1 = view(&s, &with_forecast(r.clone(), 1), DisplayMode::A, EN);
    assert_eq!(
        en1.tooltip.lines().nth(2),
        Some("Disk: 38 GB free — full in ~1 day")
    );
    // OK level shows it too.
    let ok = view(&s, &with_forecast(ok_report(), 10), DisplayMode::A, PT);
    assert_eq!(
        ok.tooltip.lines().nth(2),
        Some("Disco: 38 GB livres — enche em ~10 dias")
    );
    // No forecast: SPEC-0006's line.
    assert_eq!(
        view(&s, &r, DisplayMode::A, PT).tooltip.lines().nth(2),
        Some("Disco: 38 GB livres")
    );
    // The real-free line never gets a suffix, even on a hand-built report.
    let (full_s, full) = disk_full(400 * GB, 3 * GB);
    let v = view(&full_s, &with_forecast(full, 3), DisplayMode::A, PT);
    assert_eq!(
        v.tooltip.lines().nth(2),
        Some("Disco: 3,0 GB realmente livres")
    );
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn tooltip_forecast_hidden_while_storage_critical() {
    let mut st = Stream::new();
    st.sample.disk = Some(disk(9 * GB, 8 * GB));
    st.at(0);
    st.sample.disk = Some(disk(12 * GB, 8 * GB));
    st.forecast = Some(Forecast {
        days: 2,
        decline_per_day: GB,
    });
    let r = st.at(5).clone();
    assert_eq!(
        (r.dims.storage.level, r.forecast),
        (StorageLevel::Critical, None)
    );
    // Critical by hysteresis with available ≥ 10 GB and real free ≥ 7 GB:
    // SPEC-0007 §3.5 gives the available wording, with no forecast suffix.
    let v = view(&st.sample, &r, DisplayMode::A, PT);
    assert_eq!(v.tooltip.lines().nth(2), Some("Disco: 12 GB livres"));
    // Real free below 7 GB in the same zone: the real-free wording.
    st.sample.disk = Some(disk(12 * GB, 6 * GB));
    let r = st.at(7).clone();
    let v = view(&st.sample, &r, DisplayMode::A, PT);
    assert_eq!(
        v.tooltip.lines().nth(2),
        Some("Disco: 6,0 GB realmente livres")
    );
    st.sample.disk = Some(disk(9 * GB, 8 * GB));
    let r = st.at(10).clone();
    let v = view(&st.sample, &r, DisplayMode::A, PT);
    assert_eq!(v.tooltip.lines().nth(2), Some("Disco: 9,0 GB livres"));
}

// --- SPEC-0029 AC-7 ---

/// A plain burst of swap-outs does not say that memory is short; a Critical
/// one, with macOS under pressure, does.
#[test]
fn swapping_words() {
    let swap = |severity, culprits| {
        let level = match severity {
            Severity::Critical => Level::Critical,
            _ => Level::Strained,
        };
        let r = reason(ReasonKind::Swapping, severity, culprits);
        report(level, StorageLevel::Ok, vec![r])
    };
    let line = |r: &HealthReport, locale| {
        let v = view(&ok_sample(), r, DisplayMode::A, locale);
        let cause = v.tooltip.lines().nth(1).unwrap().to_owned();
        (cause, v.a11y_label)
    };
    let burst = swap(Severity::Strained, vec![chrome(61 * GIB / 10)]);
    let (cause, label) = line(&burst, PT);
    assert_eq!(
        cause,
        "Usando o disco como memória: Google Chrome usa 6,1 GB"
    );
    assert_eq!(label, "Breathbar: Pesado — usando o disco como memória");
    let (cause, label) = line(&burst, EN);
    assert_eq!(cause, "Using the disk as memory: Google Chrome uses 6.1 GB");
    assert_eq!(label, "Breathbar: Under strain — using the disk as memory");
    let bare = swap(Severity::Strained, vec![]);
    assert_eq!(line(&bare, PT).0, "Usando o disco como memória");
    assert_eq!(line(&bare, EN).0, "Using the disk as memory");
    let critical = swap(Severity::Critical, vec![]);
    assert_eq!(
        line(&critical, PT),
        (
            "Pouca memória".to_owned(),
            "Breathbar: Crítico — pouca memória".to_owned()
        )
    );
}

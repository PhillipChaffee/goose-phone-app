# Optimization decisions

No optimization was selected before release. The phase-boundary checks cover two functional journeys and the client replay measures decoded history on Linux. Neither supplies a matching pair for the phone’s release timings. The [performance audit](performance-audit.md) records the six scenarios and their comparison conditions.

As a check on the decision rule, a disposable synthetic launch comparison improved by 20 ms, then an independent repeat regressed by 1 ms. That candidate fails the requirement for a repeatable improvement. No app change or new baseline follows from those numbers.

Keep the original Simulator reference. If the release comparison reproduces a bottleneck, record the affected operation, comparison SHAs, expected improvement, variation and secondary costs before editing the app. A physical-device study requires a separate owner decision.

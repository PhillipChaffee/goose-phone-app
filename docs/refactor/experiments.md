# Optimization decisions

The [release comparison](performance-audit.md) identified no reproducible slowdown. All 36 installed trials passed. The two original Simulator instances had been replaced, so every timing pair was incomparable. The [corrected release comparison](mac-verification-results.md#phase-10-576ae0c-37) returned exactly zero for all 78 ordinary and 12 control intervals when given identical inputs in control mode. Ordinary mode rejected both sets of reused inputs. The [separate Linux replay](performance.md#release-replay-check) accepted independent bundles and returned zero deltas for an identical-input control. It rejected reused observations in ordinary mode. These checks do not supply a repeatable phone bottleneck. No optimization was selected.

As a check on the decision rule, a disposable synthetic launch comparison improved by 20 ms, then an independent repeat regressed by 1 ms. That candidate fails the requirement for a repeatable improvement. No app change or new baseline follows from those numbers.

Keep the original Simulator reference. If a later matched comparison reproduces a bottleneck, record the affected operation, comparison SHAs, expected improvement, variation and secondary costs before editing the app. A physical-device study requires a separate owner decision.

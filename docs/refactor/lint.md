# Mobile checks and follow-up work

Keep the [current CI workflow](../../.github/workflows/ci.yml) and [secret scan](../../.github/workflows/secret-scan.yml). The [project guide](../../AGENTS.md) lists local commands. The [frozen scenarios](protected.json) require a checkout with the original signed report and its history.

## Shared CI follow-up

The shared rules remain advisory. Resolve these issues in a separate change before replacing required checks.

- The task-marker rule flagged the real Todoist key 37 times. Test the revised rule against both that key and an actual task marker. Four frozen functions exceeded the shared complexity limit.
- The default mutation command examined only the phone app. Selecting the whole workspace added 1,452 mutations across both clients and mocks. Repeat the trial with GTK, WebKitGTK and libxdo on the scheduled runner. The proposed 85% score in 60 minutes remains unverified.
- Review dependency, license and source findings against the candidate. Preserve test placement, protected scenarios, device compilation, layout and secret checks. Verify hosted check names and the coverage upload before changing branch protection.
- Confirm a scheduled run and artifact download for the [replay workflow](../../.github/workflows/replay-benchmark.yml) on its dedicated runner.

[Original policy trial](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/lint.md#shared-ci-follow-up) · [Dependency findings](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/lint.md#phase-9-dependency-review)

## Release dependency comparison

The offline OSV scan found six distinct advisory groups both before and after the Apple dependency update. A second match for [RUSTSEC-2026-0717](https://rustsec.org/advisories/RUSTSEC-2026-0717.html) came from the [Tao adapter](../../platform/tao/src/lib.rs). That advisory concerns X11, which neither phone uses. The layout checker had zero findings. [Scan inputs and results](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/lint.md#release-dependency-comparison)

## Release coverage

On `6120710` the local coverage run reported 96.30% lines, 95.58% regions and 96.57% functions. CI requires at least 95% workspace line coverage and a successful Coveralls upload. [Original coverage run](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/lint.md#release-coverage)

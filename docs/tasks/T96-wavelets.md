# T96: Wavelets (B8 slice): Decompose, Reconstruction, Denoise, Smooth, Continuous Wavelet

**Status:** all five tools merged on 2026-11-16 from branch `wavelets`. Origin 2016 measured
the same day (`docs/spec/analysis-tools.md` section 19, fixtures `tools/origin-ref/t96/t96-origin.json`). Built: Decompose, Reconstruction, Denoise, Smooth
(`crates/calc/src/wavelet.rs`, `crates/core/src/analysis/wavelet.rs`, `crates/app/src/dialogs/wavelet.rs`, `argos analyze wavelet-decompose | wavelet-reconstruct |
wavelet-denoise | wavelet-smooth`, MCP `wavelet_decompose | wavelet_denoise | wavelet_smooth`; tests `crates/calc/tests/origin_wavelet.rs`) and Continuous Wavelet
(`crates/calc/src/cwt.rs`, `Tool::ContinuousWavelet` in the same core module, `argos analyze cwt --with <scale column> --wavelet morlet|dgauss|mexhat --param N`,
the window in `dialogs/wavelet.rs`; test `crates/calc/tests/origin_cwt.rs`: 43 Origin runs, all three wavelets, 1e-12; the formula is the integrated, sampled mother
wavelet of 19.6). Not built, no script route in Origin and not measured: Continuous Wavelet's pseudo-frequency output, coefficient matrix and image plot, and the MCP
tool for `cwt` and `wavelet_reconstruct` (they need a second column). Denoise now uses the documented
`sqtwolog` coefficient-count formula. Periodic padding resolves all archived short boundary cases;
additional lengths, wavelets, deeper boundaries and large-length depth limits remain open (19.4).

**Periodic Smooth follow-up (2026-11-30).** Origin 2016 outputs for odd and even
inputs fit padding in 128-point blocks, depth selected from the original length
up to six levels, and a minimum cutoff count equal to the final approximation
length. Argos applies that rule for Periodic Smooth and returns the original
sample count. Zero-padded Smooth uses the same padding and cutoff floor, matching
all six archived DB2 cases at lengths 100 and 128. Analysis Tools 19.5 records
the measurements and the remaining reference coverage.

**Denoise follow-up (2026-12-01).** Padding before the periodic transform reproduces
all 13 archived sixteen-point DB2 boundary outputs, including their endpoints. Argos
uses Smooth's 128-point blocks and keeps the original output length. The short fixtures
do not distinguish that block size from other sufficiently long padding. The documented
`sqrt(2 log10(detail count))` threshold replaces the `sqtwolog` fit and matches every
archived threshold bracket and output. Short Zero-padded denoise remains unmeasured.
A conservative periodic depth guard retains the fresh Origin 2016 refusal of
600 points at level 7. The complete large-length acceptance rule still needs measurement.

**Size:** L. **Spec:** `docs/spec/analysis-tools.md` section 19 (19.1 wavelets, 19.2 `dwt`, 19.3 `idwt`, 19.4 `wtdenoise`,
19.5 `wtsmooth`, 19.6 `cwt`, 19.7 windows, 19.8 not measured).
**Inventory:** Analysis > Signal Processing > Wavelet: Decompose... · Reconstruction... · Denoise... · Smooth... · Continuous
Wavelet... (5 items, tagged `T96`; X-Functions `dwt`, `idwt`, `wtdenoise`, `wtsmooth`, `cwt`).

## Goal

The five items do what Origin 2016's do, built in the layout of the existing signal tools (FFT, FFT Filters, Hilbert, Envelope,
Coherence, Decimation: `analysis-tools.md` 13 to 16; `crates/calc/src/decimate.rs` is the closest model: options struct, pure
function, one result sheet, errors that mirror Origin's refusals). Order of work, one commit each and each item enabled only
when it matches the spec:

1. **Decompose** and **Reconstruction** (exact, simplest).
2. **Smooth** (position rule) and **Denoise** (custom and documented `sqtwolog` thresholds, archived boundaries matched).
3. **Continuous Wavelet** (closed form found, 19.6).

## Origin facts (measured 2026-11-16, `re-workspace/scratch/t96/`, local only; generators in `tools/origin-ref/t96/`)

- **21 wavelets**: Haar, DB2 to DB10, Bior1.1 to 3.7 (Bior1.1, 1.3, 1.5, 2.2, 2.4, 2.6, 2.8, 3.1, 3.3, 3.5, 3.7). No other
  families. Filters are PyWavelets' `haar`, `dbN`, `biorX.Y` (to 1e-15). Extension modes: Periodic (default) and Zero-padded.
- **`dwt`** (one level): `ca[k] = sum_j lo[j] x[2k+1-j]`, `cd[k]` with `hi`; periodic wraps (`n/2` values, odd `n` refused),
  zero-padded gives `floor((n+L-1)/2)` values (= `pywt.dwt(mode='zero')`). Output: two new columns `DWT_CA1`, `DWT_CD1`.
- **`idwt`**: `y[2k+j-(L-2)] += ca[k] rl[j] + cd[k] rh[j]`, periodic modulo `2N`, zero-padded drops outside `0..2N-L+1`
  (length `2N-L+2`); unequal lengths follow `ca`. Output column `IDWT_Result1`.
- **`wtdenoise`**: levels 1 to `level` of the periodic or zero-padded decomposition, **hard threshold, one common
  `T = thrd/100 * max|d|` (custom, `>=`)**, approximation untouched; `sqtwolog` uses
  `sqrt(2 log10(N_cd))`, counting all detail coefficients in the selected levels. Level limit:
  periodic `floor(log2 n) - 1`, zero-padded `floor(log2 n)`; Haar with zero-padded refused for power-of-two lengths.
  Periodic denoise pads before transforming, matching the archived short boundary cases (19.4).
- **`wtsmooth`**: detail coefficients are laid out coarsest first. The last
  coefficients are zeroed and the approximation is kept for reconstruction.
  Periodic mode applies the block size, depth and cutoff floor measured in 19.5.
- **`cwt`** (closed form, 19.6): output sheet `CWTResults1`, rows = samples, columns = scales in the given order (real numbers); the mother
  wavelet sampled at 1024 points on [-8, 8] (Morlet, MexHat) or [-5, 5] (DGauss), running integral, scale cut to its integer part
  (scales below 1 refused), filter `ip[floor(i / (a step))]`, `-sqrt(a)` times the first difference of the convolution, the middle `n` values;
  wave number cut to an integer, Morlet 5 to 20, DGauss order 1 to 8. Matrix output, image plot and pseudo-frequency are not reachable from a script.
- **Windows** (19.7): titles `Decompose: dwt`, `Reconstruction: idwt`, `Denoise: wtdenoise`, `Smooth: wtsmooth`, `Continuous
  Wavelet: cwt`, fields and defaults in the table there; Denoise and Smooth have a preview pane.

## Where

- `crates/calc/src/wavelet.rs` (new): filter tables for the 21 wavelets (write the coefficients as numbers in the source with
  the Daubechies and biorthogonal tables from the literature or from a clean derivation, not copied from PyWavelets' files;
  check them against `t96-origin.json` to 1e-12), `dwt`, `idwt`, multilevel helpers, `denoise`, `smooth`; `crates/calc/src/cwt.rs`
  (new) for the continuous transform. One line each in `crates/calc/src/lib.rs`.
- `crates/core/src/analysis.rs`: additive `Tool::WaveletDecompose`, `WaveletReconstruct`, `WaveletDenoise`, `WaveletSmooth`,
  `ContinuousWavelet` (specs in a new module `crates/core/src/analysis/wavelet.rs`, as `Tool::Decimate(DecimateSpec)` does for
  its options); results as ordinary sheets/columns named as in 19.2 to 19.6 (long name, comment).
- `crates/app/src/menus.rs`: the `grey_sub("Wavelet", ...)` block becomes a `sub("Wavelet", [item(..)...])` with five
  `Cmd::Analyze(AnalysisKind::...)` items; `crates/app/src/dialogs/analysis.rs` (new `AnalysisKind` values and one option
  function each, like `decimate_options`; put the five windows in a new file `crates/app/src/dialogs/wavelet.rs` and call it
  from there); `crates/ops/src` (`argos analyze wavelet-decompose | wavelet-reconstruct | wavelet-denoise | wavelet-smooth | cwt`);
  `crates/mcp`. **Another session (T57, branch `deconv-stft`) edits the same menu block, `analysis.rs` and `dialogs/analysis.rs`:
  keep edits additive and local, merge `main` often.**
- Tests: `crates/calc/tests/origin_wavelet.rs` reading `tools/origin-ref/t96/t96-origin.json` (or a small Rust fixture file in
  the style of `crates/calc/tests/fixtures/*.rs`: copy the numbers, label the tolerance), a UI test in
  `crates/app/src/app/ui_tests.rs`, and `--show` screenshots of the five windows.

## Steps

1. `wavelet.rs`: tables, `dwt`/`idwt` for both extension modes; tests against the `dwt` and `idwt` blocks of the fixture (1e-12),
   the odd-length refusal, perfect reconstruction for all 21 wavelets. Tool, windows and menu items for Decompose and
   Reconstruction; output columns named as in 19.2 and 19.3.
2. Smooth: apply tail zeroing and the measured periodic rule in 19.5. Check the archived
   periodic fixtures and the new 4–1024-sample measurements. Zero-padded DB2 fixtures
   at lengths 100 and 128 now match. Reference checks for other Zero-padded wavelets
   and lengths remain open.
3. Denoise: custom threshold and documented `sqtwolog` formula as in 19.4. Tests cover
   the archived full outputs and threshold brackets, including all samples of the 13
   `denoise_boundary` signals after periodic padding. Keep the measured level limits and
   Haar zero-padded refusal. Expand reference coverage for other short lengths, wavelets,
   deeper periodic boundaries and short Zero-padded inputs.
4. Continuous Wavelet (done): found by recognising the half-sample centre as the first difference of an integrated, sampled
   wavelet; tested to 1e-12 on 43 Origin runs; output sheet `CWTResults1` in the input book (short names A, B, ... where Origin
   names the first column `Coefficient`).
5. Measure what 19.8 lists when cheap (Results Log lines, missing values, the matrix output and the image plot through the
   window, the pseudo-frequency), update section 19.
6. Each tool: one undo step, ordinary sheets, delete the five lines from `docs/tasks/greyed-items.md`, `python
   tools/greyed-count.py --write` (revert its change to `HANDOFF.md`), update this brief's Status and the README row.

## Done when

The five menu items are enabled and match the spec on the fixture within the stated tolerances (the open corners named in the
spec are either solved or still listed there with a visible note in the window); fmt, strict clippy, `cargo test --workspace` and
`python3 tools/greyed-count.py --check` pass; the inventory lines are deleted; the README row says done.

## Don't

- Do not use Symlets, Coiflets or other families: Origin offers 21 wavelets only.
- Do not use pywt's `periodization` mode or the symmetric mode for "Periodic": the alignment is the one in 19.2 (circular
  shift of `periodization`).
- Do not implement Denoise's `custom` as soft thresholding, per-level thresholds or a universal threshold with a noise estimate
  from the data: it is hard, one `T` over all levels, relative to the largest coefficient.
- Do not implement Smooth as "zero the smallest coefficients" or "zero the finest levels": it zeros the last `K` entries of the
  coarse-to-fine layout.
- Do not call the `cwt` numbers Origin's where they are fitted or scipy-checked; label them as in the spec.
- Do not edit `HANDOFF.md` beyond your own claim; keep edits to `analysis.rs`, `menus.rs`, `dialogs/analysis.rs` and
  `crates/ops/src/*.rs` additive.

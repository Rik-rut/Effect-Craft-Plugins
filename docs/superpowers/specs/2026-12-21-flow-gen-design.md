# FlowGen — Neural Frame Interpolation & Retiming Plugin for EffectCraft

**Date:** 2026-12-21  
**Author:** Rik-rut  
**Status:** Draft for Spec Review  
**Target Platform:** EffectCraft v0.27.x Desktop & CLI (Windows x64 — Discrete GPU, Integrated GPU, and CPU fallback)  
**License:** `MIT OR Apache-2.0` (clean-room implementation; incorporates MIT-licensed RIFE neural optical flow architecture & Microsoft ONNX Runtime DirectML)

---

## 1. Overview & Motivation

**FlowGen** (`io.github.rik-rut.flow-gen`) is a native GPU-accelerated neural frame interpolation, slow-motion retiming, and optical-flow motion blur plugin for **EffectCraft v0.27.x**, appearing under **Effect ▸ Time ▸ FlowGen**.

Legacy optical-flow retimers rely on classic gradient/block-matching flow fields that tear, stretch, and smear on fast motion, thin edges, crossing limbs, anime linework, and scene cuts. FlowGen replaces that pipeline with:

1. **Open-source MIT-licensed RIFE (`hzwer/Practical-RIFE` v4.25/v4.26)** neural bidirectional optical flow + learned occlusion mask, running natively on Windows DirectX 12 GPUs (discrete NVIDIA/AMD/Intel GPUs and integrated Intel/AMD GPUs) via **ONNX Runtime + DirectML**, with automatic CPU fallback.
2. **Anti-Warp Ensemble & Anti-Warp Shield** — symmetric forward/reverse (2-Way) and flip-augmented (4-Way) inference combined with forward-backward consistency, Jacobian folding detection, and photometric residual gating to eliminate rubbery warping artifacts.
3. **Recursive FPS Upscale Cascade** — optional `2x / 4x / 8x` binary `t = 0.5` subdivision with per-instance subtree caching for clean extreme slow-motion.
4. **Freeze-Frame / Duplicate Cadence Removal** — skips duplicate frames in animation shot on 2s/3s or stuttery captures, with localized **Fine Detail / Particle Rescue** so 1s particles do not vanish or smear.
5. **Auto Scene-Cut Guard** — automatic multi-cue hard-cut detection (`Snap to Nearest`, `Hold Previous`, or `Crossfade`) so cuts never morph or warp.
6. **Built-in Optical-Flow Motion Blur** — reuses the already-computed motion vectors for edge-aware directional shutter blur on velocity ramps.
7. **Complete Timeline Retiming** — supports constant & keyframed `Speed %` curve integration, `Auto TimeRemap / Comp FPS`, and `Manual Source Frame`.

### Why an External Effect Helper (API 2)?
EffectCraft's sandboxed WebAssembly ABI 1/2 runs on CPU inside `wasmi` and only exposes immediate neighbor frames (`t ± 1/fps`), making arbitrary-time retiming and GPU neural inference impossible in `.wasm`. EffectCraft v0.27.x's **External Effect Helper Protocol v1** (`effectcraft/docs/external-helpers.md`) provides:
- `input_at(layer_time)` for arbitrary source-frame fetching (upstream masks and effects included),
- `params_at(layer_time)` and `key_times` for integrating keyframed speed curves,
- `frame_rate`, `frame_range`, and stable `instance` keys for per-instance caching,
- Zero-copy shared-file premultiplied `f32` RGBA HDR frame exchange, and
- Native DirectX 12 / DirectML GPU execution isolated out-of-process from EffectCraft.

### Clean-Room Guarantee
All Rust code, HLSL/CPU image kernels, scripts, installer UI, and documentation are 100% original under `MIT OR Apache-2.0`. Third-party components are strictly permissive open-source upstream distributions:
- **RIFE v4.25/v4.26** (`hzwer/Practical-RIFE`, MIT License) — exported cleanly via our own `scripts/prepare_assets.py` script into a flow-exposing ONNX graph (`rife_flowgen.onnx`).
- **ONNX Runtime DirectML** (`Microsoft.ML.OnnxRuntime.DirectML`, MIT License) — loaded dynamically via the `ort` Rust crate.
- Zero proprietary binaries, encrypted weights, assets, code, or trademarked names.

---

## 2. Plugin Contract & Parameter Specification

### 2.1 Identity & Registration
- **Source Folder:** `helpers/flow-gen/` (standalone Rust workspace with `[workspace]` in `Cargo.toml` and committed `Cargo.lock`)
- **Effect ID:** `io.github.rik-rut.flow-gen` *(immutable after first release)*
- **Display Name:** `FlowGen`
- **Category:** `Time`
- **Manifest API Version:** `2`
- **Padding:** `padding: false` (output stays within layer frame bounds)
- **Helper Binary:** `effectcraft-helper-flow-gen.exe`
- **Installer Binary:** `FlowGen-Setup.exe`

### 2.2 Parameter Manifest (Declaration Order)
All parameters are declared in EffectCraft Plug-in API 2 format, organized with `group` paths so Effect Controls stays clean and discoverable:

| # | `id` | `name` | `group` | Type & Constraints | Default |
|---|---|---|---|---|---|
| 1 | `engine_mode` | `Interpolation Engine` | `""` | `popup`: `["Neural Flow AI (GPU)", "Neural Flow AI (CPU)", "Frame Blend (Preview)"]` | `0` |
| 2 | `time_mode` | `Time Control Mode` | `""` | `popup`: `["Speed % (Time Stretch)", "Auto TimeRemap / Comp FPS", "Manual Source Frame"]` | `0` |
| 3 | `speed_pct` | `Speed %` | `""` | `slider`: min `-1000.0`, max `1000.0`, slider `0.0..400.0`, decimals `1` | `50.0` |
| 4 | `integrate_speed` | `Integrate Keyframed Speed` | `""` | `checkbox` | `true` |
| 5 | `start_frame_offset` | `Start Frame Offset` | `""` | `slider`: min `-100000.0`, max `100000.0`, slider `0.0..1000.0`, decimals `1` | `0.0` |
| 6 | `source_frame` | `Source Frame` | `""` | `slider`: min `-100000.0`, max `100000.0`, slider `0.0..1000.0`, decimals `2` | `0.0` |
| 7 | `motion_blur` | `Motion Blur Amount` | `""` | `slider`: min `0.0`, max `200.0`, slider `0.0..100.0`, decimals `1` | `0.0` |
| 8 | `cadence_mode` | `Freeze-Frame Detection` | `"Freeze Frame & Cuts"` | `popup`: `["Off (Raw Source)", "Global Freeze-Frame Dedupe", "Smart Multi-Layer"]` | `0` |
| 9 | `dedupe_sens` | `Detection Sensitivity` | `"Freeze Frame & Cuts"` | `slider`: min `0.0`, max `100.0`, slider `0.0..100.0`, decimals `1` | `50.0` |
| 10 | `dedupe_range` | `Search Range (0=Auto)` | `"Freeze Frame & Cuts"` | `slider`: min `0`, max `16`, integer `true` | `0` |
| 11 | `particle_rescue` | `Fine Detail / Particle Rescue` | `"Freeze Frame & Cuts"` | `checkbox` | `true` |
| 12 | `scene_cut_guard` | `Auto Scene-Cut Guard` | `"Freeze Frame & Cuts"` | `checkbox` | `true` |
| 13 | `scene_cut_thresh` | `Scene-Cut Threshold` | `"Freeze Frame & Cuts"` | `slider`: min `5.0`, max `100.0`, slider `5.0..100.0`, decimals `1` | `38.0` |
| 14 | `scene_cut_action` | `On Scene Cut` | `"Freeze Frame & Cuts"` | `popup`: `["Snap to Nearest", "Hold Previous", "Crossfade"]` | `0` |
| 15 | `cascade_mode` | `FPS Upscale Cascade` | `"Quality & Anti-Warp"` | `popup`: `["Direct Continuous (Fast)", "2x Cascade", "4x Cascade", "8x Cascade"]` | `0` |
| 16 | `ensemble_mode` | `Anti-Warp Ensemble` | `"Quality & Anti-Warp"` | `popup`: `["Fast Single-Pass", "Symmetric 2-Way (Clean)", "4-Way Studio"]` | `1` |
| 17 | `anti_warp_shield` | `Anti-Warp Shield %` | `"Quality & Anti-Warp"` | `slider`: min `0.0`, max `100.0`, slider `0.0..100.0`, decimals `1` | `35.0` |
| 18 | `motion_fluidity` | `Motion Fluidity %` | `"Quality & Anti-Warp"` | `slider`: min `0.0`, max `100.0`, slider `0.0..100.0`, decimals `1` | `100.0` |
| 19 | `quality_scale` | `Flow Pyramid Quality` | `"Quality & Anti-Warp"` | `popup`: `["Auto (Smart Resolution)", "0.5x Fast / Huge Motion", "1.0x Ultra Detail"]` | `0` |
| 20 | `flow_smoothing` | `Flow Smoothing %` | `"Quality & Anti-Warp"` | `slider`: min `0.0`, max `100.0`, slider `0.0..100.0`, decimals `1` | `15.0` |

**Default Behavior Rationale (Balanced Live-Action & Anime/Gaming):**
- Applying FlowGen immediately yields clean 2× slow-motion (`speed_pct = 50.0`) with `Symmetric 2-Way`, `Anti-Warp Shield = 35%`, `Flow Smoothing = 15%`, and `Auto Scene-Cut Guard = on`.
- `cadence_mode` defaults to `Off` so live-action subtle static shots are never misclassified, and users editing anime on 2s/3s toggle `Global Freeze-Frame Dedupe` or `Smart Multi-Layer` with one click.

---

## 3. Time Control & Source-Time Mapping (`src/time_map.rs`)

Given render request `(time: t, frame_rate: fps, frame_range, key_times)` and `PluginHost`:

1. **`Speed % (Time Stretch)` (`time_mode == 0`)**:
   - Let `t0 = frame_range.map(|(s, _)| s).unwrap_or(0.0)` and `dt_frame = 1.0 / fps.max(1e-3)`.
   - **Static / Un-integrated path** (`!integrate_speed` OR `key_times["speed_pct"]` is empty):
     - `src_frame = start_frame_offset + (t - t0) * fps * (speed_pct / 100.0)`
     - Instantaneous velocity scale `vel_scale = (speed_pct / 100.0).abs()`.
   - **Integrated Keyframed Speed path** (`integrate_speed == true` AND `speed_pct` has keyframes):
     - Integrates `∫_{t0}^{t} (speed_pct(τ) / 100.0) * fps dτ` using composite Simpson/trapezoidal quadrature at every frame boundary plus exact `key_times["speed_pct"]` knots (querying `host.params_at(τ)`).
     - Integration prefix sums are cached per `(instance, key_times_hash, sample_at_knot_signature)` so sequential rendering of a 10-second velocity ramp queries each frame's `params_at` at most once instead of `O(N²)`.
     - If `t < t0`, integrates backward cleanly; negative `speed_pct` naturally runs in reverse; `speed_pct == 0` holds the frame cleanly.
     - Instantaneous `vel_scale = (speed_pct_at_t / 100.0).abs()`.
2. **`Auto TimeRemap / Comp FPS` (`time_mode == 1`)**:
   - Sets `src_frame = start_frame_offset + t * fps`, `vel_scale = 1.0`.
   - When paired with `Freeze-Frame Detection` (`Global` or `Smart Multi-Layer`), automatically detects repeated frames from a lower-FPS source inside a higher-FPS comp (e.g., 24fps clip in a 60fps comp or Time-Remapped layer) and interpolates smoothly between the distinct frames.
   - When `cadence_mode == Off`, still interpolates cleanly if `src_frame` is non-integer (e.g., fractional `start_frame_offset` or non-integer layer time).
3. **`Manual Source Frame` (`time_mode == 2`)**:
   - Sets `src_frame = source_frame` directly.
   - Computes instantaneous `vel_scale` for motion blur via finite difference `(source_frame(t + dt) - source_frame(t - dt)) / 2` using `params_at` when `motion_blur > 0`.
4. **Range Clamping & Exact-Frame Pass-Through:**
   - When `frame_range = Some((min_s, max_s))`, clamp `src_time = src_frame / fps` to `[min_s, max_s - 1e-6]` (preventing out-of-range blank frames at clip endpoints).
   - Let `f0 = floor(src_frame)`, `f1 = f0 + 1`, `α = src_frame - f0`.
   - **Fast pass-through:** If `cadence_mode == Off`, `motion_blur <= 0.01`, and `α < 1e-4` (or `1 - α < 1e-4`), fetch the single nearest source frame via `input_at` and return immediately with zero neural inference.

---

## 4. Six-Stage Interpolation & Anti-Warp Pipeline

```text
Request(t) ─▶ [Time Map] ─▶ [1. Freeze-Frame Dedupe] ─▶ [2. Scene-Cut Guard]
                                                               │
                                                               ▼
Output(f32) ◀─ [6. Motion Blur] ◀─ [5. Anti-Warp Shield] ◀─ [4. RIFE + Ensemble] ◀─ [3. FPS Cascade]
```

### 4.1 Color Space, Alpha & HDR Handling
EffectCraft delivers and expects **premultiplied linear/working-space RGBA `f32`** (channel values may exceed `1.0` in 32-bpc HDR projects).
- **Pre-process:** Un-premultiply RGB (`rgb = premul / a.max(1e-6)`, zeroing RGB where `a <= 1e-6`). For neural flow input (which expects `[0, 1]` sRGB-like luminance range), apply reversible Reinhard highlight compression `c_nn = c / (1.0 + max(0.0, c - 1.0))` only to the neural-input tensor, while keeping the **original uncompressed `f32` HDR RGBA** frames for final warping so highlights >1.0 and alpha are preserved faithfully.
- **Post-process:** Warp the full-precision un-premultiplied `f32` RGBA channels (`R, G, B, A`) using the final refined bidirectional flow & occlusion mask, then re-premultiply (`r *= a, g *= a, b *= a`) before writing back to the exchange file.

### 4.2 Stage 1 — Freeze-Frame / Duplicate Cadence Detection (`src/dedupe.rs`)
- Each fetched frame is fingerprinted on a downsampled `96 × 54` luma+chroma grid (fast, ~15 µs) stored in a per-instance bounded LRU cache (max 64 fingerprints, max 24 full `f32` frames).
- Duplicate test between consecutive frames `k` and `k + 1`:
  - Computes global mean absolute difference (`MAD`) and 95th-percentile block difference (`P95`) over `8 × 8` tiles.
  - Sensitivity slider `dedupe_sens ∈ [0, 100]` maps monotonically to threshold `τ_mad = lerp(0.0005, 0.025, (dedupe_sens / 100.0)^2)`.
  - `Search Range`: `0` = auto (`8` frames each direction), otherwise `1..=16`.
- **`Global Freeze-Frame Dedupe`:**
  - Finds the contiguous run `[u_start, u_end]` of frames identical to `floor(src_frame)` within `Search Range`.
  - Sets `frame_a = u_start`, `frame_b = u_end + 1` (the next distinct frame), and remaps `α = ((src_frame - u_start) / (frame_b - frame_a)).clamp(0.0, 1.0)`.
- **`Smart Multi-Layer` + `Fine Detail / Particle Rescue`:**
  - When `P95` indicates >85% of tiles are static (e.g., an animated character held on 2s/3s) while ≤15% of tiles contain localized motion (sparks, rain, falling petals, lens flare moving on 1s):
    1. Still deduplicates the primary layer across `[frame_a, frame_b]` so the main character moves smoothly without stuttering.
    2. When `particle_rescue == true`, computes a soft localized 1s-change mask `M_part` from the raw adjacent frames `(raw_f0, raw_f1)` vs the held base frame, and composites the linear/local-interpolated moving particles over the deduplicated result inside `M_part` with feathering so fine particles are neither erased nor stretched.

### 4.3 Stage 2 — Auto Scene-Cut Guard (`src/scene_cut.rs`)
- Runs whenever `scene_cut_guard == true` on the resolved pair `(I0, I1)`.
- Computes a fast three-cue scene-cut score `S ∈ [0, 100]` on downsampled `128 × 72` frames:
  1. **RGB 16-bin histogram chi-square distance** (robust to fast camera motion, spikes sharply on lighting/palette changes),
  2. **Global luminance MAD**,
  3. **1 − normalized cross-correlation** of `8 × 8` luminance blocks.
  - `S = 100.0 * (0.45 * hist_dist + 0.30 * mad_norm + 0.25 * (1.0 - ncc))`.
- If `S >= scene_cut_thresh`:
  - `Snap to Nearest`: outputs `I0` if `α < 0.5` else `I1` (and bypasses motion blur across the cut).
  - `Hold Previous`: outputs `I0`.
  - `Crossfade`: outputs `(1 - α) * I0 + α * I1` in premultiplied `f32` space.

### 4.4 Stage 3 — FPS Upscale Cascade (`src/rife.rs`)
- `Direct Continuous (Fast)`: calls the neural flow engine directly at `(I0, I1, α)`.
- `2x / 4x / 8x Cascade` (depth `D = 1, 2, 3`):
  - Recursively bisects `[0.0, 1.0]` at midpoint `0.5` up to depth `D` to find the sub-interval `[lo, hi]` containing `α` (width `2^-D`), synthesizing midpoint frames `M_{0.5}`, `M_{0.25}`, `M_{0.75}`, etc. via `t = 0.5` RIFE passes.
  - Caches synthesized cascade sub-frames in a bounded per-instance LRU (max 16 frames, keyed by `(frame_a_idx, frame_b_idx, quantized_sub_t, quality_signature)`), so rendering consecutive slow-motion frames reuses the shared binary tree nodes with minimal extra GPU passes.
  - Runs the final local interpolation on `(sub_I0, sub_I1, local_α)` (or snaps directly when `local_α ≈ 0` or `1`).

### 4.5 Stage 4 — GPU Neural Optical Flow Engine (`src/gpu_adapter.rs`, `src/rife.rs`)
- **Model Architecture:** MIT-licensed **RIFE v4.25/v4.26 (`IFNet`)**, exported cleanly to `rife_flowgen.onnx` via `scripts/prepare_assets.py`.
  - **Inputs:**
    - `img0`: `(1, 3, H_pad, W_pad)` `float32` RGB in `[0, 1]`
    - `img1`: `(1, 3, H_pad, W_pad)` `float32` RGB in `[0, 1]`
    - `timestep`: `(1, 1, H_pad, W_pad)` `float32` constant tensor filled with `α`
  - **Internal precision:** FP16 weights & intermediate convolutions (keeping `rife_flowgen.onnx` compact at ~11–22 MB and enabling hardware FP16 TensorCore/ALU execution in DirectML, while keeping FP32 boundary I/O for clean interoperability across both DirectML GPU and ONNX Runtime CPU fallback).
  - **Outputs:**
    - `flow_t0`: `(1, 2, H_pad, W_pad)` `float32` backward flow `(dx, dy)` in pixels from target time `t` to `img0`
    - `flow_t1`: `(1, 2, H_pad, W_pad)` `float32` backward flow `(dx, dy)` in pixels from target time `t` to `img1`
    - `mask`: `(1, 1, H_pad, W_pad)` `float32` sigmoid occlusion weight `M ∈ [0, 1]` (`merged = M * warp(I0, flow_t0) + (1 - M) * warp(I1, flow_t1)`)
- **Smart DXGI Adapter Selection (`src/gpu_adapter.rs`):**
  - Enumerates hardware adapters via `IDXGIFactory6::EnumAdapterByGpuPreference(..., DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)`, skipping `DXGI_ADAPTER_FLAG_SOFTWARE` and zero-memory virtual display adapters.
  - Selects discrete GPU first when present, integrated Intel/AMD DX12 GPU automatically when no discrete GPU is present, and falls back cleanly to CPU when no hardware DX12 adapter exists.
  - Probes `D3D12_FEATURE_DATA_D3D12_OPTIONS4::Native16BitShaderOpsSupported` to confirm hardware FP16 support on integrated GPUs.
- **Inference Execution (`ort` with `load-dynamic`):**
  - Loads `onnxruntime.dll` (Microsoft DirectML build) from the helper's own directory (`<exe_dir>/onnxruntime.dll`).
  - `Neural Flow AI (GPU)`: initializes `DirectML` EP bound to the selected adapter ID (with CPU fallback if DirectML fails).
  - `Neural Flow AI (CPU)`: runs ONNX Runtime multi-threaded CPU EP directly.
  - `Frame Blend (Preview)`: skips ONNX inference and runs instant linear RGBA blend for rapid layout scrubbing.
- **Pyramid Scale (`quality_scale`):**
  - `Auto`: uses `1.0x` when `max(width, height) <= 1920` and adapter VRAM ≥ 2 GiB; otherwise `0.5x`.
  - `0.5x Fast / Huge Motion`: downsamples neural inputs 2× with bilinear area filter, pads to multiple of `64` (equivalent to `128` at full res), runs RIFE, upsamples `(flow_t0, flow_t1)` bilinearly (multiplying flow vectors by `2.0`) and `mask` to full resolution, then warps the **full-resolution `f32` source frames** so native detail stays sharp.
  - `1.0x Ultra Detail`: pads full-res inputs to multiple of `64` and runs RIFE at native resolution.

### 4.6 Stage 5 — Anti-Warp Ensemble, Flow Smoothing & Anti-Warp Shield (`src/anti_warp.rs`)
1. **Anti-Warp Ensemble (`ensemble_mode`):**
   - `Fast Single-Pass`: 1 inference `(f0, f1, m) = RIFE(I0, I1, α)`. Disagreement map `D = 0`.
   - `Symmetric 2-Way (Clean)` *(default)*: runs forward `(f0_a, f1_a, m_a) = RIFE(I0, I1, α)` and time-reversed `(f1_b, f0_b, m_b_rev) = RIFE(I1, I0, 1 - α)` (with `m_b = 1 - m_b_rev`):
     - Reconciled flows: `flow_t0 = 0.5 * (f0_a + f0_b)`, `flow_t1 = 0.5 * (f1_a + f1_b)`, `mask = 0.5 * (m_a + m_b)`.
     - Disagreement map: `D(x, y) = 0.5 * (||f0_a - f0_b||_2 + ||f1_a - f1_b||_2)`.
   - `4-Way Studio`: averages the `Symmetric 2-Way` result with horizontally flipped inputs (`flip_x(I0), flip_x(I1)`), negating `dx` and un-flipping outputs, and accumulates maximum disagreement into `D`.
2. **Flow Smoothing (`flow_smoothing` %):**
   - When `flow_smoothing > 0`, applies a fast separable edge-preserving Gaussian/bilateral filter (radius proportional to `flow_smoothing * scale`, edge-stopping on luminance gradient so flow does not bleed across sharp foreground silhouettes).
3. **Motion Fluidity (`motion_fluidity` %):**
   - Scales flow amplitude by `s = motion_fluidity / 100.0`: `flow_t0 *= s`, `flow_t1 *= s`. At `0%`, yields pure dissolve; at `100%`, full motion compensation.
4. **Anti-Warp Shield (`anti_warp_shield` %):**
   - Warps both full-res un-premultiplied `f32` RGBA frames `W0 = warp(I0, flow_t0)` and `W1 = warp(I1, flow_t1)` using sharp Catmull-Rom / bilinear sampling, yielding base synthesis `W_base = mask * W0 + (1 - mask) * W1`.
   - Computes per-pixel **warp-artifact risk `R(x, y) ∈ [0, 1]`** from three signals:
     - **Flow Jacobian folding / divergence:** `J = |∂u/∂x| + |∂v/∂y| + |∂u/∂y| + |∂v/∂x|` (detects extreme local stretching or fold-over).
     - **Photometric warp residual:** `E = ||W0_rgb - W1_rgb||_1 / 3` (weighted away from pure occlusion boundaries via `4 * mask * (1 - mask)`).
     - **Ensemble disagreement `D`** (normalized by frame diagonal; strongest signal in 2-Way/4-Way).
   - Controlled by `shield = anti_warp_shield / 100.0`: where `R(x, y)` exceeds threshold, smoothly blends `W_base` toward the cleaner reference (`linear_blend(I0, I1, α)` or the lower-distortion single-sided warp), eliminating stretched rubber artifacts while keeping healthy pixels 100% crisp.

### 4.7 Stage 6 — Built-In Optical-Flow Motion Blur (`src/motion_blur.rs`)
- Active when `motion_blur > 0.0` (and not suppressed by a scene cut).
- Computes per-pixel motion vector `V(x, y) = (flow_t1 - flow_t0) * vel_scale * (motion_blur / 100.0) * 0.5`.
  - When rendering an exact integer source frame (`α ≈ 0`) with `motion_blur > 0`, runs one `0.5x` RIFE flow estimate between `(t, t + 1/fps)` to obtain `V` cleanly.
- Samples `K` symmetric taps (`K = clamp(2 * ceil(|V|) + 1, 7, 17)` odd taps) centered along `p + s * V(p)` for `s ∈ [-0.5, +0.5]`.
- Uses **velocity-similarity / edge weighting**: taps whose own motion magnitude `|V(p_tap)|` is drastically smaller than `|V(p)|` (stationary foreground occluder) receive reduced weight so static foreground edges do not ghost into blurred backgrounds.
- Preserves premultiplied `f32` RGBA and HDR highlights throughout.

---

## 5. Architecture, Packaging & Installation

### 5.1 Repository & Crate Layout
```text
helpers/flow-gen/
├── Cargo.toml                  # Standalone [workspace]; bins: effectcraft-helper-flow-gen, flow-gen-setup
├── Cargo.lock                  # Committed for reproducible builds
├── README.md                   # Mandatory plugin documentation (features, install, controls, GPU/iGPU notes)
├── bridge/
│   └── FlowGen Loader.jsx      # Startup script calling app.run("effect.helpers.scan", {})
├── scripts/
│   └── prepare_assets.py       # Fetches MIT ONNX Runtime DirectML DLLs + exports MIT RIFE v4.26 ONNX
├── assets/                     # Gitignored build-time assets (onnxruntime.dll, DirectML.dll, rife_flowgen.onnx)
└── src/
    ├── main.rs                 # --effectcraft-helper server & --diagnostics CLI
    ├── lib.rs                  # Public library exports for unit & integration tests
    ├── protocol.rs             # EffectCraft Helper Protocol v1 + Exchange file I/O
    ├── manifest.rs             # API 2 manifest + FlowGenParams
    ├── time_map.rs             # Time Control modes + cached keyframed speed integration
    ├── dedupe.rs               # Freeze-Frame Dedupe + Smart Multi-Layer + Particle Rescue
    ├── scene_cut.rs            # Auto Scene-Cut Guard
    ├── gpu_adapter.rs          # DXGI high-performance adapter selection + D3D12 FP16 probe
    ├── rife.rs                 # ort DirectML/CPU inference, padding, pyramid scale, cascade cache
    ├── anti_warp.rs            # 1/2/4-Way ensemble, flow smoothing, fluidity, shield, f32 warp
    ├── motion_blur.rs          # Edge-aware optical-flow motion blur
    ├── engine.rs               # Per-instance state & 6-stage pipeline orchestrator
    └── bin/
        └── setup.rs            # Single-file GUI + CLI (--silent / --uninstall) FlowGen-Setup.exe
```

### 5.2 Single-File Installer (`FlowGen-Setup.exe`)
- Compiles in two stages (just like `apps/quick-launcher/`):
  1. `prepare_assets.py` ensures `assets/onnxruntime.dll`, `assets/DirectML.dll`, and `assets/rife_flowgen.onnx` are present and SHA-256 verified.
  2. `cargo build --release --bin effectcraft-helper-flow-gen` builds the helper binary.
  3. `cargo build --release --bin flow-gen-setup --features embed-payload` compresses/embeds the helper binary, DLLs, ONNX model, and `FlowGen Loader.jsx` into one self-contained offline **`FlowGen-Setup.exe`** (~35–45 MB).
- **Install target (per-user, no admin UAC required):**
  - `%APPDATA%\EffectCraft\helpers\flow-gen\effectcraft-helper-flow-gen.exe`
  - `%APPDATA%\EffectCraft\helpers\flow-gen\onnxruntime.dll`
  - `%APPDATA%\EffectCraft\helpers\flow-gen\DirectML.dll`
  - `%APPDATA%\EffectCraft\helpers\flow-gen\rife_flowgen.onnx`
  - `%APPDATA%\EffectCraft\Scripts\Startup\FlowGen Loader.jsx`
  - Optional (default checked): sets `scripting.allowScriptsWriteFiles: true` in `%APPDATA%\EffectCraft\prefs.json` so `FlowGen Loader.jsx` can auto-scan helpers on EffectCraft launch.
  - Registers Add/Remove Programs uninstaller at `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\EffectCraftFlowGen`.
- **CLI flags:** `--silent` (unattended install) and `--uninstall` (cleanly removes all installed files and registry entry).

### 5.3 Workspace Tooling & Documentation Updates
- Extend `tools/build.ps1`, `tools/test.ps1`, and `tools/install-local.ps1` with first-class `-Type helpers` support staging into `plugins/helpers/<slug>/`.
- Add `helpers/flow-gen/README.md` and update root `README.md` **Plugins** table with links to `helpers/flow-gen/README.md`, `helpers/flow-gen/src/main.rs`, and `plugins/helpers/flow-gen/FlowGen-Setup.exe`.

---

## 6. Error Handling & Reliability

1. **Zero-Crash Guarantee:** All inference, GPU init, file I/O, and tensor operations return `Result` and are caught before protocol reply. Unexpected panics inside a render call are isolated via `std::panic::catch_unwind` so EffectCraft never hits its 3-crash helper blocklist.
2. **Graceful Degradation Chain:**
   - `Neural Flow AI (GPU)` → if DirectML fails to initialize or throws a device-removed/OOM error, logs diagnostics to `%LOCALAPPDATA%\EffectCraftFlowGen\flowgen.log` and falls back automatically to ONNX Runtime CPU EP; if the model file is missing/corrupt, falls back to clean linear blend while reporting a clear diagnostic warning.
3. **Bounded Memory:**
   - Per-instance LRU limits: max 24 full `f32` source frames, max 64 downsampled fingerprints, max 16 cascade sub-frames.
   - Changing frame resolution automatically clears resolution-dependent buffers; `Request::Destroy { instance }` immediately frees all per-instance state.
4. **Determinism:** All CPU/GPU passes are deterministic (fixed seed-free kernels, fixed tap schedules) so scrubbing and multi-pass renders produce consistent frames.

---

## 7. Verification & Acceptance Criteria

1. **Unit & Algorithm Tests (`cargo test` in `helpers/flow-gen/`):**
   - **Protocol:** `hello`, `describe`, `render` with `input_at` & `params_at`, nested renders, `destroy`, `ping`, `shutdown`.
   - **Time Control:** constant speed (50%, 200%, -50%, 0%), integrated keyframed velocity ramp accuracy against analytical integral, `Auto TimeRemap`, `Manual Source Frame`, `frame_range` clamping, exact-frame fast path.
   - **Dedupe & Scene Cut:** 2s/3s duplicate cadence collapsing, `Smart Multi-Layer` + `Particle Rescue` preserving moving 1s particles on static background, hard-cut detection returning zero warp across cuts (`Snap`, `Hold`, `Crossfade`).
   - **Anti-Warp & Motion Blur:** flow smoothing stability, `Anti-Warp Shield` reducing error on synthetic occluding/folding flow, optical-flow blur producing symmetric streaks along motion vector without bleeding stationary edges, HDR `>1.0` & premultiplied alpha preservation.
   - **Real RIFE ONNX Inference (GPU DirectML + CPU):** runs `rife_flowgen.onnx` on synthetic horizontally translated high-contrast shapes; asserts midpoint (`α = 0.5`) achieves >30 dB PSNR against analytical ground truth and outperforms linear blend cleanly.
2. **End-to-End EffectCraft CLI Verification (`.\tools\test.ps1 -Name flow-gen`):**
   - Runs `effectcraft-cli` with `EFFECTCRAFT_HELPERS=1` and `EFFECTCRAFT_HELPER_PATH` pointing to staged `plugins/helpers/flow-gen/`.
   - Verifies `effect.helpers.list` reports `FlowGen` running and `effect.plugins.list` contains `io.github.rik-rut.flow-gen`.
   - Creates a test comp with an animated solid/shape moving across frames, applies `io.github.rik-rut.flow-gen` at 50% speed, renders intermediate frames to PNG/buffer, and confirms smooth midpoint motion with zero errors.
   - Validates `bridge/FlowGen Loader.jsx` through `effectcraft-cli script`.
3. **Hardware & Installer Verification:**
   - Runs `effectcraft-helper-flow-gen.exe --diagnostics` and verifies DXGI selects the high-performance hardware GPU (RTX 5060 Ti on this workstation) with DirectML + FP16 active.
   - Verifies `FlowGen-Setup.exe` builds cleanly with embedded assets and passes `--silent` install & `--uninstall` smoke tests.

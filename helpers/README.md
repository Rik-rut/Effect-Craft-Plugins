# `helpers/` — External Effect Helpers (Reserved)

This folder is reserved for future **Plug-in API 2 External Effect Helpers** (`effectcraft-helper-<name>.exe`).

## When to use an External Helper instead of a WASM Effect

Prefer WebAssembly plug-ins in `effects/` by default because they are sandboxed, cross-platform, single-file `.wasm` binaries, and eligible for EffectCraft's built-in **Plug-in Library**.

Reach for an External Effect Helper only when an effect strictly requires API 2 capabilities unavailable to WASM:
- **Output padding / expanded bounds** (`EffectPlugin::padding`, e.g., unbounded glows or blurs beyond the layer rectangle).
- **Layer input parameters** (`type: "layer"` + `PluginHost::layer_input`), `point3`, `text`, or `hidden` opaque data parameters.
- **Arbitrary-time frame sampling** (`PluginHost::input_at` beyond immediate prev/next frames).
- **Native SIMD / GPU acceleration** where the `wasmi` CPU interpreter is too slow.

See `effectcraft/docs/external-helpers.md` and `effectcraft/docs/plugins.md#plug-in-api-2-native-plug-ins` for the full protocol specification.

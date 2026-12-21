# Lockfile-only additions

Rows: 4.

| Package | Version | Role / targets | Declared license | Exact license files |
| --- | --- | --- | --- | --- |
| rsqlite-vfs | 0.2.0 | sqlite-wasm-rs dependency; not in x86 release graph | MIT | **NONE IN CRATE** |
| sqlite-wasm-rs | 0.7.0 | wasm-only dependency; not in x86 release graph | MIT | `licence-files/lockfile-only/sqlite-wasm-rs-0.7.0/LICENSE` |
| thiserror | 2.0.21 | sqlite-wasm-rs / rsqlite-vfs dependency; not in x86 release graph | MIT OR Apache-2.0 | `licence-files/lockfile-only/thiserror-2.0.21/LICENSE-APACHE`<br>`licence-files/lockfile-only/thiserror-2.0.21/LICENSE-MIT` |
| thiserror-impl | 2.0.21 | proc-macro dependency of thiserror; not in x86 release graph | MIT OR Apache-2.0 | `licence-files/lockfile-only/thiserror-impl-2.0.21/LICENSE-APACHE`<br>`licence-files/lockfile-only/thiserror-impl-2.0.21/LICENSE-MIT` |

See the [rsqlite-vfs licence gap evidence](../evidence/rsqlite-vfs-licence-gap.md)
for the missing `rsqlite-vfs` licence file.

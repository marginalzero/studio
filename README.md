# KrustDB Studio

A desktop workspace for q databases, built with Tauri, React and the standalone Rust client in `crates/krustdb-client`.

## Build locally

Use stable Rust with edition 2024 support, Node.js 22 or later, npm, and the native build dependencies for Tauri 2. On Linux include WebKitGTK 4.1, GTK 3 and DBus development packages. From the repository root run

```sh
npm --prefix ui ci
npm --prefix ui run build
cargo build --locked --release -p krustdb-studio
```

Launch `target/release/krustdb-studio` or the Windows executable of the same name. With the Tauri 2 CLI installed, build a local application bundle from `desktop` using `cargo tauri build --no-sign -- --locked`. The client library also builds alone with `cargo build --locked -p krustdb-client`.

## Working with data

Enter a loopback host and port or choose verified TLS. Test a connection before saving it. Credentials are optional, in q's user or user:password form. Use the OS credential store to remember a credential on save. Scripts and enabled history are local plaintext, so avoid putting secrets in them.

Open Tables, then choose a table to browse. Use a fully qualified name for a specific namespace. Pages use live offsets. Inserts and deletes between reads can move rows. Use the column selector to narrow a large result. Double-click a cell or press Enter to inspect its exact bytes.

Browse mode limits the desktop commands. Server permissions still govern access. Enable a separate execution session to run q. Queries can change shared globals. Some peers reset namespace after every request. To run under a namespace, include the namespace instruction in the submitted text. Stopping a local wait leaves the server outcome unknown.

Typed JSON v1 includes ordered column names, q tags, attributes, key columns and row arrays. The raw field contains lowercase hex for little-endian numeric bytes, original symbol bytes without the terminator, GUID bytes in transmission order, or a full encoded value for a mixed cell. Timestamps are nanoseconds from 2000-01-01. Use the raw field for lossless interchange. CSV uses quoted UTF-8 fields, doubled quotes and CRLF records. Spreadsheet mode prefixes formula-like text with an apostrophe. It also transforms negative numbers.

## Development builds and rollback

This is a development build. Platform installers, signing and third-party distribution rights remain under review. Before an upgrade, quit Studio and back up the application data directory for `com.marginalzero.krustdb.studio`. Keep the prior app. If an upgrade fails, quit the new build and restore the prior directory and app together. Credentials reside separately in the OS store and may require re-entry. No engine upgrade is performed by Studio.

Run `node desktop/inventory.mjs <artifact>` in the build checkout to write an adjacent JSON file with the SHA-256 digest, native host toolchain, lockfile digests and declared dependency licenses. The inventory includes build dependencies and optional npm targets. Verify signatures and review the actual bundled libraries and notices separately before distribution.

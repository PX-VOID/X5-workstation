# Vendored runtime binaries

Third-party binaries needed by the Phase 6 tools runtime. They are shipped
because the APK must work offline for its base system; tool packages
(`git`, `nano`, `python3`, ...) are installed later with `apk`.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans.

- `proot-arm64` — Termux proot 5.1.107.106, aarch64, from
  `proot_5.1.107.106_aarch64.deb` (GPL-2.0-or-later; see `proot-COPYING`).
  Source: https://github.com/termux/proot. The ELF `NEEDED` string
  `libtalloc.so.2` was changed to `libtalloc.so` so all native libraries use
  Android's `lib*.so` packaging.
- `proot-loader-arm64` — the matching static aarch64 proot loader from the
  same package. Runs from `nativeLibraryDir` (`PROOT_LOADER`) so guest ELFs
  are mapped instead of `execve`'d from the app data directory (Android 10+
  W^X rule).
- `libtalloc.so` — Termux libtalloc 2.6.0 aarch64
  (LGPL-3.0-or-later; see `libtalloc-COPYING`).
- `libandroid-shmem.so` — Termux libandroid-shmem 0.7 aarch64
  (BSD-2-Clause; see `libandroid-shmem-COPYING`).
- `../app/src/main/assets/alpine-minirootfs-arm64.tgz` — Alpine Linux 3.20.9
  minirootfs for aarch64 from
  https://dl-cdn.alpinelinux.org/alpine/v3.20/releases/aarch64/
  (packages under their own licenses).

All four native binaries are copied to
`app/src/main/jniLibs/arm64-v8a/` with `lib*.so` names by
`scripts/build-rust.sh`.

SHA-256:

    b1e7e4c58043d0d2d1f995d4727952d860130e62d3eaca222f5efe72682701c7  vendor/proot-arm64
    ef18c93524913172a5858f62945233c31a63e729ff21635a797a2703dba003a2  vendor/proot-loader-arm64
    84475798e07c8174dbbfaec70a827fdb02f19ffa69a589380c13e7507fd0e731  vendor/libandroid-shmem.so
    71983028b0c38e5e3efe635a3c249724d6af73dfee7c40731430b397599e6cb5  vendor/libtalloc.so
    7e8b4adbf33b1363b90b50e614bbe7bf3d2c8863f9f1718cbc65a883b27c2f43  app/src/main/assets/alpine-minirootfs-arm64.tgz

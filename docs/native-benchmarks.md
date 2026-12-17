# Native Windows rewrite: initial benchmark

Measured on marcmy's Windows PC (Ryzen 7 5800X), on December 16, 2026. The native build uses optimized Rust/MSVC, Win32 controls and the Windows HTTPS stack.

| Metric | Electron (alpha.1) | Native (alpha.2) |
| --- | ---: | ---: |
| Portable executable bytes | 110,842,486 | 666,112 |
| Portable executable size (MiB) | 105.71 | 0.64 |
| Startup, median of 5 | Not measured | 79.3 ms |
| Total working set, median of 5 | Not measured | 14.75 MiB |
| Private committed bytes, median of 5 | Not measured | 2.13 MiB |
| CPU time during 5 seconds idle | Not measured | 0 ms recorded |
| Application processes | Not measured | 1 |

The Electron size is the actual GitHub release asset reported by the GitHub API, not an estimate or its expanded installation size. The native executable is about 166 times smaller. The runtime sample was taken on an initial optimized build of 555,008 bytes, before the decimal-formatting fix and visual-parity polish; the final statically linked audit build size is shown above.

For each native launch, measured from Start-Process to WaitForInputIdle and availability of the main window handle, then sampled process memory after 350 ms. Network refresh was disabled for these steady-state measurements. The five startup samples were 127.5, 123.9, 73.0, 79.3 and 70.8 ms. CPU time was sampled using Windows process accounting, whose resolution means zero recorded time does not prove literally zero CPU use.

Validation: Rust unit tests, formatting, Clippy, optimized build, native window smoke test (default, custom shipping, reset, live shipping costs, weight steppers, reentrant light/dark edit painting and DPI-change preservation), original browser/updater tests, and a live HTTPS request to the public USPS rate feed. Clipboard formatting is covered in the calculation tests; interactive clipboard, popup selection and appearance on other DPI settings still merit user testing. No Electron runtime benchmark was performed, so no startup or memory speedup is asserted.

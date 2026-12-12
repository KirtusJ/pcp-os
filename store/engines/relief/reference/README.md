# Original rendering sources

These files preserve the research implementation behind Relief. They are reference material outside the Rust host and guest build. Work on copies as some historical scripts write their outputs in the current directory.

| Component | Files and use |
|---|---|
| Scientific figure compiler | renderer.py, screen.c, graph.c and clock_scene.py compile text masks, lines, harmonic traces and fixed-point markers for tiled guest scenes. |
| Laboratory state | ramp.py, evolve.py and gridcheck.py supply the switched trajectory, basis and numerical controls. The main block of evolve.py alone evolves a different protocol. Use ramp.py for the Store example. |
| Relief | relief.py assembles the corrected 512-square mesh implementation from oscillator.c, relief.c and the drawing helpers. compile_scene.py is the earlier flat 256-square variant. |
| Acquisition and composition | capture.py, master.py, fieldcheck.py and stripes.py describe the earlier VM adapter, tile assembly, checks and film export. |
| Related detector view | flight.py, camera.py and detector.c preserve the separate exposure pipeline. |
| Historical records | The JSON files describe the original calculations and guest runs. The independent Store run is in the engine's evidence directory. |

The [original research checkpoint](https://github.com/KirtusJ/From-Prephysical-Hypotheses-to-Physical-Models/tree/876cfe45bf6656202d41a34e239eec3f918acf3b/Director_G/reviews/port_measurement/oscillator) gives the model context. The C relief includes the corrected boundary stencil. The old label compiler uses locally installed Segoe UI faces. No font binaries are included. The earlier capture adapter expects a particular Windows research VM, supervisor and compiler, and the earlier film assembler expects its frame directories. These historical interfaces are retained for comparison. The [Rust renderer and test harness](../README.md) replace those dependencies for everyday use.

To regenerate the packaged inputs in a disposable copy of this directory, install NumPy and SciPy, run `python -B ramp.py`, then `python -IB ../tools/prepare.py evolution.npy regenerated`. Compare the three binary files with the shipped assets. This procedure does not need the legacy drawing or capture tools.

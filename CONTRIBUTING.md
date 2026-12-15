# Contributing to Chimera Winds

For a playing problem, start with the smallest phrase that reproduces it. Give the MIDI note numbers, velocities, timing, wheel range and controller values. Include the instrument, plugin format, host version, sample rate and buffer size. Say what you expected to hear and where the sound changes. Use your own short MIDI or audio example.

For a code change, start from the [build instructions](README.md#build-from-source). Run `make verify` at the repository root. The tests cover the physical models, MIDI handling and the CLAP host. The default build plays didgeridoo. Use the `harmonica-v1` feature for the release instrument and `harmonica` for the Lab.

Keep plugin IDs and parameter IDs stable so saved projects reopen. Allocate buffers before playback. For a change in the audio path, add a regression test and check that the same MIDI produces the same samples across buffer sizes. If the tone changes, compare the same phrase at matched loudness and describe the audible difference.

In your pull request, list the commands you ran and which hosts you tried. Keep private recordings, credentials, local paths and generated build folders out of the patch. Report security issues privately to the maintainers.

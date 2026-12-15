"""Offline calibration. The production build reads only the resulting Rust constants."""

import re
from pathlib import Path
import numpy as np

root = Path(__file__).resolve().parents[2] / "crates/chimera-winds-plugin/src"


def read(name):
    text = (root / name).read_text()
    return {
        k: np.fromstring(v.strip().rstrip(","), sep=",")
        for k, v in re.findall(r"const (\w+): \[f64; \d+\] = \[([^\]]+)\]", text)
    }


def dense(name, x):
    p = read("harp/" + name + ".rs")
    for j in range(3):
        b = p["B" + str(j)]
        x = x @ p["W" + str(j)].reshape(len(b), -1).T + b
        if "W" + str(j + 1) not in p:
            return x
        x = np.tanh(x)


def grid(*axes):
    return np.stack(np.meshgrid(*axes, indexing="ij"), axis=-1)


def tables():
    # Discrete semitone interval, previous note duration.
    d, t = np.moveaxis(grid(np.arange(-8, 9) / 8, np.linspace(-0.8, 1.5, 33)), -1, 0)
    yield "SLIDE", dense("flow_weights", np.stack([d, abs(d), t], -1))[..., :2]
    # Key, strike velocity and recent breath variation.
    yield (
        "CUP",
        dense(
            "arc_weights",
            grid(
                np.arange(-13, 12) / 10,
                np.linspace(-0.9, 0.5, 13),
                np.linspace(-0.66, 1, 11),
            ),
        ),
    )
    # Six plates/ranges, square-root bend fraction and pressure.
    a, u, p = np.moveaxis(
        grid(np.arange(6), np.linspace(-1, 1, 49), np.linspace(-0.3, 1, 15)), -1, 0
    )
    yield (
        "POSTURE",
        dense("motor/weights", np.stack([u, a % 3 - 1, p, np.sign(a - 2.5)], -1)).clip(
            0, 1
        ),
    )
    # Low draws. Sample the attack at 5 ms increments.
    h, t, s = np.moveaxis(
        grid([-1, 1], np.linspace(0.035, 0.635, 121), np.linspace(-0.88, 0.88, 11)),
        -1,
        0,
    )
    yield (
        "ATTACK",
        dense(
            "motor/feel_weights",
            np.stack([h, 2 * np.exp(-t / 0.06) - 1, 2 * np.exp(-t / 0.24) - 1, s], -1),
        ),
    )
    p = read("reed/controls.rs")
    yield "FIXED", p["BASE"] * 0.5
    # Step response to steady breath, 10 ms ticks, through settlement.
    n, b = np.moveaxis(grid(np.arange(-18, 19, 2) / 18, np.linspace(-1, 1, 11)), -1, 0)
    state = np.zeros(n.shape + (10,))
    frames = []
    for i in range(41):
        x = np.stack([n, b, np.full_like(b, np.exp(-0.25 * i))], -1)
        state = np.tanh(
            x @ p["X"].reshape(10, 3).T + state @ p["R"].reshape(10, 10).T + p["B"]
        )
        frames.append(np.tanh(state @ p["W"].reshape(4, 10).T + p["C"]))
    yield "REED", np.stack(frames, axis=2)


with (root / "production/calibration.rs").open("w") as out:
    print(
        "// Generated offline by research/harp/distill.py. Fixed point, 12 fractional bits.",
        file=out,
    )
    for name, a in tables():
        print(name, a.shape, a.min(), a.max())
        data = np.rint(a.flatten() * 4096)
        assert np.max(abs(data)) < 32767
        print(
            f"#[rustfmt::skip]\npub(super) static {name}: [i16; {data.size}] = [",
            file=out,
        )
        for j in range(0, len(data), 20):
            print(
                "    " + ",".join(map(str, data[j : j + 20].astype(int))) + ",",
                file=out,
            )
        print("];", file=out)

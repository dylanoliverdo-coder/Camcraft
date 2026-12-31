#!/usr/bin/env python3
# Provenance: original twisted hexagonal bar whose twist changes hand at its middle.
"""Generate a closed hexagonal bar along X whose section turns along it.

The twist is phi(x) = 0.08 * x^2 / 32 rad: the corners wind one way on
the X- half, run straight along X at X0 and wind the other way on the
X+ half (a left-hand helix that becomes a right-hand one). The six
corner creases are the guide edges the case picks.
"""
import math
from pathlib import Path

CORNER_R = 6.0      # hexagon corner radius, mm
HALF_LENGTH = 16.0  # the bar spans X-16 to X16
STEP = 0.5          # axial step between stations


def phi(x):
    return 0.08 * x * x / (2.0 * HALF_LENGTH)


def point(x, j):
    theta = phi(x) + 2.0 * math.pi * (j % 6) / 6.0
    return (round(x, 8), round(CORNER_R * math.cos(theta), 8), round(CORNER_R * math.sin(theta), 8))


def mesh():
    n = int(round(2.0 * HALF_LENGTH / STEP))
    xs = [-HALF_LENGTH + 2.0 * HALF_LENGTH * i / n for i in range(n + 1)]
    triangles = []
    for i in range(n):
        for j in range(6):
            a, b = point(xs[i], j), point(xs[i], j + 1)
            c, d = point(xs[i + 1], j + 1), point(xs[i + 1], j)
            triangles.append((a, b, c))
            triangles.append((a, c, d))
    low, high = (-HALF_LENGTH, 0.0, 0.0), (HALF_LENGTH, 0.0, 0.0)
    for j in range(6):
        triangles.append((low, point(xs[0], j + 1), point(xs[0], j)))
        triangles.append((high, point(xs[-1], j), point(xs[-1], j + 1)))
    check(triangles)
    return triangles


def check(triangles):
    """Every directed edge occurs once and has one reverse edge; normals face out."""
    edges = set()
    for tri in triangles:
        u = [tri[1][i] - tri[0][i] for i in range(3)]
        v = [tri[2][i] - tri[0][i] for i in range(3)]
        n = (u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0])
        if sum(c * c for c in n) < 1e-14:
            raise ValueError("degenerate triangle")
        centre = [sum(p[i] for p in tri) / 3.0 for i in range(3)]
        outward = (centre[0] if abs(abs(centre[0]) - HALF_LENGTH) < 1e-6 else 0.0,
                   centre[1], centre[2])
        if sum(n[i] * outward[i] for i in range(3)) <= 0.0:
            raise ValueError("inward facing triangle")
        for edge in zip(tri, tri[1:] + tri[:1]):
            if edge in edges:
                raise ValueError("repeated directed edge")
            edges.add(edge)
    if any((q, p) not in edges for p, q in edges):
        raise ValueError("mesh has an open edge")


def main():
    triangles = mesh()
    points = sorted(set(p for tri in triangles for p in tri))
    ids = {p: i + 1 for i, p in enumerate(points)}
    lines = ["# Original twisted hexagonal bar: 32 mm along X, 6 mm corner radius; "
             "the twist changes hand at X0."]
    lines += ["v %.8f %.8f %.8f" % p for p in points]
    lines += ["f " + " ".join(str(ids[p]) for p in tri) for tri in triangles]
    out = Path(__file__).with_name("guided.obj")
    out.write_text("\n".join(lines) + "\n")
    print(f"{out.name}: {len(points)} vertices, {len(triangles)} triangles; closed oriented mesh")


if __name__ == "__main__":
    main()

"""A spare soul drum for the grave pistol: the magazine the left hand swaps
in when it reloads. The same drum as the pistol's, every chamber loaded, on
its own node through the origin: its body, `soul_cylinder`, and its six
lights, `soul_cylinder_chambers`, which print in the reaper's spot.

It is held round its sides, as a hand holds a can: its axis runs through the
fist, its chambers at the thumb, so they show over the fingers and the hand
can push it onto the crane's pin (`viewmodel.rs` HAND_TO_DRUM)."""

import math

from mathutils import Matrix

from lib import core

from . import common


def build(parent):
    root = core.empty("viewmodel_soul_cylinder", parent)

    # The drum is built with its chambers facing +Y.
    for mesh in common.drum("soul_cylinder", root):
        mesh.data.transform(Matrix.Rotation(math.pi / 2, 4, "X"))

    return root

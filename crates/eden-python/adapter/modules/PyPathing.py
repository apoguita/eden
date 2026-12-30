"""Eden's own route finding: the way a click on the ground walks."""

from enum import IntEnum

import eden_state


class PathStatus(IntEnum):
    Idle = 0
    Pending = 1
    Ready = 2
    Failed = 3


Idle, Pending, Ready, Failed = PathStatus


class PathPlanner:
    def __init__(self):
        self.reset()

    def reset(self):
        self._status, self._path = PathStatus.Idle, []

    def plan(self, start_x, start_y, start_z, goal_x, goal_y, goal_z):
        self.compute_immediate(start_x, start_y, start_z, goal_x, goal_y, goal_z)

    def compute_immediate(self, start_x, start_y, start_z, goal_x, goal_y, goal_z):
        # The third number is the plane, as in the DLL.
        way = eden_state.ask(
            "path", float(start_x), float(start_y), int(start_z), float(goal_x), float(goal_y), int(goal_z)
        )
        self._path = [tuple(map(float, point)) for point in way or ()]
        self._status = PathStatus.Ready if self._path else PathStatus.Failed
        return self._path

    def get_status(self):
        return self._status

    def is_ready(self):
        return self._status == PathStatus.Ready

    def was_successful(self):
        return self._status == PathStatus.Ready

    def get_path(self):
        return self._path

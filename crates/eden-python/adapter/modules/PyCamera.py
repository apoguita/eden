"""Eden's camera, to read. Eden moves it itself."""

import math

import eden_state


class Point3D:
    def __init__(self, x=0.0, y=0.0, z=0.0):
        self.x, self.y, self.z = x, y, z


def _camera():
    return eden_state.now["camera"] if eden_state.now else None


class PyCamera:
    def __init__(self):
        self.GetContext()

    def GetContext(self):
        import PyAgent

        given = _camera() or {"eye": (0.0, 0.0, 0.0), "target": (0.0, 0.0, 0.0), "fov": 0.0}
        eye, target = given["eye"], given["target"]
        self.look_at_agent_id = PyAgent.get_controlled_character_id()
        self.position, self.camera_pos_to_go = Point3D(*eye), Point3D(*eye)
        self.look_at_target, self.look_at_to_go = Point3D(*target), Point3D(*target)
        away = [t - e for t, e in zip(target, eye)]
        self.camera_zoom = self.distance2 = self.dist_to_go = math.hypot(*away)
        self.yaw = self.yaw_to_go = self.yaw_right_click = math.atan2(away[1], away[0])
        # The camera looks up at -1 and down at 1: heights grow downwards.
        self.pitch = self.pitch_to_go = self.pitch_right_click = (
            math.asin(away[2] / self.camera_zoom) if self.camera_zoom else 0.0
        )
        self.field_of_view = self.field_of_view2 = given["fov"]

    def GetCameraUnlock(self):
        return False

    def ComputeCameraPos(self):
        return self.position.x, self.position.y, self.position.z


def get_field_of_view():
    return (_camera() or {"fov": 0.0})["fov"]


def get_yaw():
    return PyCamera().yaw


def get_camera_unlock():
    return False

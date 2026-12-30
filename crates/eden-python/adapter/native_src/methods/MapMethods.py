"""Travelling and the maps' own rows."""

import eden_state
from placeholders import NotOnEden


class MapMethods:
    @staticmethod
    def GetMapInfo(map_id):
        from Py4GWCoreLib.native_src.context.InstanceInfoContext import eden_area

        return eden_area(map_id) if map_id > 0 else None

    @staticmethod
    def SkipCinematic():
        import PyMap

        return PyMap.skip_cinematic()

    @staticmethod
    def Travel(map_id, region=0, district_number=0, language=0):
        import PyMap

        return PyMap.travel(map_id, region, district_number, language)

    @staticmethod
    def TravelGH(key=None):
        """The own guild hall."""
        if key is not None:
            raise NotOnEden("MapMethods.TravelGH to another guild's hall")
        eden_state.order("guild_hall")
        return True

    @staticmethod
    def LeaveGH():
        eden_state.order("leave_hall")
        return True

    @staticmethod
    def LogouttoCharacterSelect():
        eden_state.order("logout")

    @staticmethod
    def EnterChallenge():
        import PyMap

        return PyMap.enter_challenge()

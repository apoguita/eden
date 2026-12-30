"""The connection's delay, in milliseconds."""

import eden_state


class PingHandler:
    def __init__(self):
        self._least = self._most = 0

    def Terminate(self):
        pass

    def _ping(self):
        now, average = eden_state.asked("ping") or (0, 0)
        if now:
            self._least = min(self._least or now, now)
            self._most = max(self._most, now)
        return now, average

    def GetCurrentPing(self):
        return self._ping()[0]

    def GetAveragePing(self):
        return self._ping()[1]

    def GetMinPing(self):
        self._ping()
        return self._least

    def GetMaxPing(self):
        self._ping()
        return self._most

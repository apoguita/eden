"""What the player does, as orders to Eden."""

import eden_state


def _player():
    import PyPlayer

    return PyPlayer.PyPlayer()


class PlayerMethods:
    @staticmethod
    def Move(x, y, zPlane=0):
        # Eden finds the plane itself, as for a click on the ground.
        eden_state.order("move", float(x), float(y))

    @staticmethod
    def GetPlayerStatus():
        return int(_player().GetPlayerStatus())

    @staticmethod
    def SetPlayerStatus(status):
        return _player().SetPlayerStatus(int(status))

    @staticmethod
    def ChangeTarget(agent_id):
        _player().ChangeTarget(agent_id)

    @staticmethod
    def InteractAgent(agent_id, call_target=False):
        _player().InteractAgent(agent_id, call_target)

    @staticmethod
    def DepositFaction(allegiance):
        eden_state.order("faction", int(allegiance), 5000)

    @staticmethod
    def SetActiveTitle(title_id):
        eden_state.order("title", int(title_id))

    @staticmethod
    def RemoveActiveTitle():
        eden_state.order("no_title")

    @staticmethod
    def SendChat(channel, message):
        import PyChat

        return PyChat.send_chat(channel, message)

    @staticmethod
    def SendWhisper(name, message):
        import PyChat

        return PyChat.send_chat_by_name(name, message)

    @staticmethod
    def SendChatCommand(message):
        return PlayerMethods.SendChat("/", message)

    @staticmethod
    def SendFakeChat(channel, message):
        import PyChat

        PyChat.send_fake_chat(channel, message)

    @staticmethod
    def SendRawDialog(dialog_id):
        _player().SendDialog(dialog_id)

    @staticmethod
    def SendSkillTrainerDialog(skill_id):
        from Py4GWCoreLib.py4gwcorelib_src.Utils import Utils

        PlayerMethods.SendRawDialog(Utils.SkillIdToDialogId(skill_id))

    @staticmethod
    def SendBalthazarSkillUnlockDialog(skill_id, use_pvp_remap=True):
        from Py4GWCoreLib.py4gwcorelib_src.Utils import Utils

        PlayerMethods.SendRawDialog(Utils.BalthazarSkillIdToDialogId(skill_id, use_pvp_remap=use_pvp_remap))

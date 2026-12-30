"""The party, from Eden's own, and what the player does in it."""

import eden_state
import eden_text
from placeholders import NotOnEden

# The names the DLL knows heroes by (`src/GW/party/party_bindings.cpp`).
_HEROES = {
    "": 0, "Norgu": 1, "Goren": 2, "Tahlkora": 3, "Master Of Whispers": 4, "Acolyte Jin": 5,
    "Koss": 6, "Dunkoro": 7, "Acolyte Sousuke": 8, "Melonni": 9, "Zhed Shadowhoof": 10,
    "General Morgahn": 11, "Magrid The Sly": 12, "Zenmai": 13, "Olias": 14, "Razah": 15,
    "M.O.X.": 16, "Keiran Thackeray": 17, "Jora": 18, "Pyre Fierceshot": 19, "Anton": 20,
    "Livia": 21, "Hayda": 22, "Kahmu": 23, "Gwen": 24, "Xandra": 25, "Vekk": 26,
    "Ogden Stonehealer": 27, "Mercenary Hero 1": 28, "Mercenary Hero 2": 29,
    "Mercenary Hero 3": 30, "Mercenary Hero 4": 31, "Mercenary Hero 5": 32,
    "Mercenary Hero 6": 33, "Mercenary Hero 7": 34, "Mercenary Hero 8": 35, "Miku": 36,
    "Zei Ri": 37,
}
# What "every hero" is for the game.
_ALL_HEROES = 0x28
_CONNECTED, _TICKED = 1, 2
_NONE = {
    "id": 0, "players": [], "heroes": [], "henchmen": [], "others": [], "hard_mode": False,
    "hard_mode_unlocked": False, "leader": False, "defeated": False,
}


def _party():
    return eden_state.asked("party") or _NONE


def _order(name, *args):
    if eden_state.now is None:
        return False
    eden_state.order(name, *args)
    return True


class Hero:
    def __init__(self, hero=0):
        self._id = _HEROES.get(hero, 0) if isinstance(hero, str) else int(hero)
        if not 0 <= self._id <= 37:
            self._id = 0

    def GetID(self):
        return self._id

    def GetName(self):
        return next((name for name, id in _HEROES.items() if id == self._id), "")

    def GetProfession(self):
        return next((h["professions"][0] for h in _party()["heroes"] if h["hero"] == self._id), 0)

    def __eq__(self, other):
        return isinstance(other, Hero) and self._id == other._id

    def __hash__(self):
        return hash(self._id)

    def __repr__(self):
        return f"Hero({self._id})"


class PartyTick:
    def __init__(self, ticked=False):
        self._ticked = ticked

    def IsTicked(self):
        return self._ticked

    def SetTicked(self, ticked):
        self._ticked = ticked

    def ToggleTicked(self):
        self._ticked = not self._ticked

    def SetTickToggle(self, enable):
        set_tick_toggle(enable)


class PlayerPartyMember:
    def __init__(self, login_number=0, called_target_id=0, is_connected=False, is_ticked=False):
        self.login_number, self.called_target_id = login_number, called_target_id
        self.is_connected, self.is_ticked = is_connected, is_ticked


class HeroPartyMember:
    def __init__(self, agent_id=0, owner_player_id=0, hero_id=0, level=0):
        self.agent_id, self.owner_player_id = agent_id, owner_player_id
        self.hero_id, self.level = hero_id, level
        self.primary = self.secondary = 0


class HenchmanPartyMember:
    def __init__(self, agent_id=0, profession=0, level=0):
        self.agent_id, self.profession, self.level = agent_id, profession, level


def _hero(hero):
    member = HeroPartyMember(hero["agent"], hero["owner"], hero["hero"], hero["level"])
    member.primary, member.secondary = hero["professions"]
    return member


def _me():
    me = eden_state.now and eden_state.now["me"]
    return me["agent"] if me else 0


class PetInfo:
    model_file_id1 = model_file_id2 = 0

    def __init__(self, owner_agent_id):
        # 0 is the player.
        self.owner_agent_id = int(owner_agent_id) or _me()
        pet = eden_state.asked("pet", self.owner_agent_id) or {"agent": 0, "mode": 0, "target": 0, "name": []}
        self.agent_id, self.behavior, self.locked_target_id = pet["agent"], pet["mode"], pet["target"]
        self.pet_name = eden_text.text(pet["name"])


class PyParty:
    def __init__(self):
        self.GetContext()

    def GetContext(self):
        party = _party()
        self.party_id = party["id"]
        self.players = [
            PlayerPartyMember(p["player"], 0, bool(p["flags"] & _CONNECTED), bool(p["flags"] & _TICKED))
            for p in party["players"]
        ]
        self.heroes = [_hero(hero) for hero in party["heroes"]]
        self.henchmen = [HenchmanPartyMember(h["agent"], h["profession"], h["level"]) for h in party["henchmen"]]
        self.others = list(party["others"])
        self.is_in_hard_mode = party["hard_mode"]
        self.is_hard_mode_unlocked = party["hard_mode_unlocked"]
        self.party_player_count = len(self.players)
        self.party_hero_count = len(self.heroes)
        self.party_henchman_count = len(self.henchmen)
        self.party_size = self.party_player_count + self.party_hero_count + self.party_henchman_count
        self.is_party_defeated = party["defeated"]
        self.is_party_loaded = get_is_party_loaded()
        self.is_party_leader = party["leader"]
        self.tick = PartyTick(get_is_party_ticked())

    def SetHardMode(self, flag):
        return set_hard_mode(flag)

    def RespondToPartyRequest(self, party_id, accept):
        return respond_to_party_request(party_id, accept)

    def AddHero(self, hero_id):
        return add_hero(hero_id)

    def KickHero(self, hero_id):
        return kick_hero(hero_id)

    def KickAllHeroes(self):
        return kick_all_heroes()

    def AddHenchman(self, henchman_id):
        return add_henchman(henchman_id)

    def KickHenchman(self, henchman_id):
        return kick_henchman(henchman_id)

    def KickPlayer(self, player_id):
        return kick_player(player_id)

    def InvitePlayer(self, player_id):
        return invite_player_by_id(player_id)

    def ReturnToOutpost(self):
        """After a defeat."""
        return _order("return")

    def LeaveParty(self):
        return leave_party()

    def FlagHero(self, agent_id, x, y):
        return flag_hero_agent(agent_id, x, y)

    def FlagAllHeroes(self, x, y):
        return flag_all(x, y)

    def UnflagHero(self, agent_id):
        return flag_hero_agent(agent_id, float("inf"), float("inf"))

    def UnflagAllHeroes(self):
        return unflag_all()

    def GetHeroAgentID(self, hero_index):
        return get_hero_agent_id(hero_index)

    def GetAgentHeroID(self, agent_id):
        return get_agent_hero_id(agent_id)

    def GetAgentIDByLoginNumber(self, login_number):
        member = next((p for p in _party()["players"] if p["player"] == login_number), None)
        if member and member["agent"]:
            return member["agent"]
        import PyAgent

        return PyAgent.get_agent_id_by_login_number(login_number)

    def GetPlayerNameByLoginNumber(self, login_number):
        return eden_text.text(eden_state.asked("name", self.GetAgentIDByLoginNumber(login_number)))

    def GetPetInfo(self, owner_agent_id):
        return PetInfo(owner_agent_id)

    def SetPetBehavior(self, behaviour, lock_target_id):
        set_pet_behavior(behaviour, lock_target_id)

    def IsHeroFlagged(self, hero):
        """By the hero's place, from 1; 0 is the whole party."""
        flags = _flags()
        return 0 <= hero < len(flags) and flags[hero] is not None

    def IsAllFlagged(self):
        return self.IsHeroFlagged(0)

    def GetAllFlagX(self):
        return (_flags()[0] or (0.0, 0.0))[0]

    def GetAllFlagY(self):
        return (_flags()[0] or (0.0, 0.0))[1]

    def SearchParty(self, search_type, advertisement):
        return search_party(search_type, advertisement)

    def SearchPartyCancel(self):
        return search_party_cancel()

    def SetHeroBehavior(self, agent_id, behavior):
        set_hero_behavior(agent_id, behavior)

    def GetIsPlayerTicked(self, player_id):
        return any(p["player"] == player_id and p["flags"] & _TICKED for p in _party()["players"])

    def UseHeroSkill(self, hero_id, skill_slot, target_id):
        import PySkillbar

        # The DLL takes the hero's place in the party, 1 to 7, whatever the
        # name says. Reforged's own callers give the agent.
        heroes = _party()["heroes"]
        index = next((i for i, h in enumerate(heroes, 1) if h["agent"] == hero_id), hero_id)
        if not 1 <= index <= len(heroes):
            return
        PySkillbar.hero_use_skill(target_id, skill_slot, index)

    def SetHeroSkillAIEnabled(self, hero_agent_id, skill_slot, enabled):
        return set_hero_skill_ai_enabled(hero_agent_id, skill_slot, enabled)


def _flags():
    return eden_state.asked("flags") or [None] * 8


def invite_player_by_name(name):
    return bool(name) and _order("invite_name", " ".join(name.split()))


def search_party(search_type, advertisement=""):
    return _order("search", int(search_type), " ".join(advertisement.split()))


def search_party_cancel():
    return _order("search_end")


def set_tick_toggle(enable):
    """The party window's mark turns with one click: Eden's own option."""
    _order("listener", "tick_toggle", int(bool(enable)))


def tick(flag=True):
    return _order("tick", int(bool(flag)))


def get_party_size():
    return get_party_player_count() + get_party_hero_count() + get_party_henchman_count()


def get_party_player_count():
    return len(_party()["players"])


def get_party_hero_count():
    return len(_party()["heroes"])


def get_party_henchman_count():
    return len(_party()["henchmen"])


def get_is_party_defeated():
    return _party()["defeated"]


def get_is_party_in_hard_mode():
    return _party()["hard_mode"]


def get_is_hard_mode_unlocked():
    return _party()["hard_mode_unlocked"]


def get_is_party_ticked():
    players = _party()["players"]
    return bool(players) and all(p["flags"] & _TICKED for p in players)


def _member(player_index):
    players = _party()["players"]
    if player_index == 0xFFFFFFFF:
        me = eden_state.now["me"] if eden_state.now else None
        return next((p for p in players if me and p["player"] == me["player"]), None)
    return players[player_index] if 0 <= player_index < len(players) else None


def get_is_player_ticked(player_index=0xFFFFFFFF):
    member = _member(player_index)
    return bool(member and member["flags"] & _TICKED)


def get_is_player_loaded(player_index=0xFFFFFFFF):
    member = _member(player_index)
    return bool(member and member["flags"] & _CONNECTED)


def get_is_party_loaded():
    players = _party()["players"]
    return bool(players) and all(p["flags"] & _CONNECTED for p in players)


def get_is_leader():
    return _party()["leader"]


def set_hard_mode(flag):
    return _order("hard_mode", int(bool(flag)))


def respond_to_party_request(party_id, accept):
    return _order("accept_party" if accept else "decline_party", int(party_id))


def return_to_outpost():
    """After a defeat."""
    _order("return")


def leave_party():
    return _order("leave_party")


def add_hero(hero_id):
    return _order("add_hero", int(hero_id))


def kick_hero(hero_id):
    return _order("kick_hero", int(hero_id))


def kick_all_heroes():
    return _order("kick_hero", _ALL_HEROES)


def add_henchman(agent_id):
    return _order("add_henchman", int(agent_id))


def kick_henchman(agent_id):
    return _order("kick_henchman", int(agent_id))


def invite_player_by_id(player_id):
    return _order("invite", int(player_id))


def kick_player(player_id):
    return _order("kick_player", int(player_id))


def flag_hero_agent(agent_id, x, y):
    return bool(agent_id) and _order("flag", int(agent_id), float(x), float(y))


def flag_hero(hero_index, x, y):
    return flag_hero_agent(get_hero_agent_id(hero_index), x, y)


def unflag_hero(hero_index):
    return flag_hero(hero_index, float("inf"), float("inf"))


def flag_all(x, y):
    return _order("flag_all", float(x), float(y))


def unflag_all():
    return flag_all(float("inf"), float("inf"))


def set_pet_behavior(behavior, lock_target_id=0):
    """0 fight, 1 guard, 2 avoid combat. Fighting takes a living foe: the
    given one, or the player's target."""
    import PyAgent

    now, target = eden_state.now, 0
    if now is None or not PetInfo(0).agent_id:
        return False
    if int(behavior) == 0:
        target = int(lock_target_id) or PyAgent.get_target_id()
        foe = next((a for a in now["agents"] if a["id"] == target), None)
        if foe is None or foe.get("allegiance") != 3:
            return False
    return _order("pet", int(behavior), target)


def set_hero_behavior(agent_id, behavior):
    return _order("hero_mode", int(agent_id), int(behavior))


def set_hero_skill_ai_enabled(hero_agent_id, skill_slot, enabled):
    """`skill_slot` is 1 to 8. The game only has a switch: it is thrown when
    the skill is not yet as asked."""
    bar = eden_state.asked("bar", int(hero_agent_id))
    if bar is None or not 1 <= skill_slot <= 8:
        return False
    if bool(bar["disabled"] >> skill_slot - 1 & 1) == bool(enabled):
        _order("hero_ai", int(hero_agent_id), skill_slot - 1)
    return True


def get_hero_agent_id(hero_index):
    import PyAgent

    return PyAgent.get_hero_agent_id(hero_index)


def get_agent_hero_id(agent_id):
    return next((h["hero"] for h in _party()["heroes"] if h["agent"] == agent_id), 0)

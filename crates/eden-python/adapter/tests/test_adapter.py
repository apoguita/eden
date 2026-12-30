"""The adapter with the unchanged Reforged library and an invented map:

    py -3.13 -B test_adapter.py <Reforged folder>
"""

import json
import pathlib
import sys
import tempfile
import time
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
REFORGED = sys.argv.pop(1)

import eden_boot
from placeholders import NotOnEden

PLAYER, ENEMY, NPC, ITEM = 10, 11, 12, 13


def agent(id, **over):
    row = dict(
        id=id, kind="living", model=0x2000_0005, x=0.0, y=0.0, plane=0, z=-5.0, facing=0.0,
        vx=0.0, vy=0.0, moving=False, size=[24.0, 72.5], hp=1.0, max_hp=480, status=0, level=20, team=0, allegiance=6,
        regen=0.0, skill=0, primary=1, secondary=2, energy=None, state=[68, 7], boss=False, combo=0, attack=None,
    )  # fmt: skip
    return row | over


def state(x=100.0, flags=0):
    return {
        "tick": 5000,
        "typed": [],
        "events": [],
        "camera": None,
        "map": {"id": 148, "outpost": False, "observing": False, "uptime": 9000, "flags": flags,
                "cinematic": False, "rect": None, "icons": None},
        "me": {"agent": PLAYER, "player": 3},
        "party": {"hard_mode": False, "players": [[3, 1]]},
        "agents": [
            agent(PLAYER, x=x, y=50.0, model=0x3000_0003, allegiance=1, hp=0.5),
            agent(ENEMY, x=300.0, allegiance=3, status=0x10, hp=0.0),
            agent(NPC, x=-20.0),
            agent(ITEM, kind="item", model=77),
        ],
    }


ANSWERS = {
    "party": {"id": 1, "leader": True, "hard_mode_unlocked": False, "heroes": [], "henchmen": [],
              "others": [], "hard_mode": False, "defeated": False,
              "players": [{"player": 3, "agent": PLAYER, "flags": 1}]},
    "player": {"target": ENEMY, "stats": [900] + [0] * 14, "caps": [5000] * 4, "titles": []},
    "effects": {"effects": [], "buffs": []},
    "name": [65, 98, 99],
}


# What the actions of actions.txt need besides.
MORE = {
    "party": ANSWERS["party"] | {
        "hard_mode_unlocked": True,
        "heroes": [{"agent": 21, "owner": 3, "hero": 6, "level": 20, "professions": [1, 2], "mode": 1, "target": ENEMY}],
    },
    "flags": [[5.0, 6.0], None, None, None, None, None, None, None],
    "alcohol": [3, 60],
    "agent": {"animation": [68, 0x99, 1.5], "guild": 7, "npc": [9000, 0x18], "hands": [[31, 27], [32, 24]],
              "modes": 5, "morale": 85, "minions": 3},
    "area": {"here": {"region": 2, "language": 3, "district": 1}, "foes": [0, 0], "world_map": False}
    | dict.fromkeys(("unlocked", "missions", "bonus", "hard_missions", "hard_bonus", "vanquished"), []),
    "trade": {"open": True, "submitted": False, "mine": []},
    "merchant": {"pages": [], "trader_buy": [], "trader_sell": [], "quote": [0, 0], "done": 0, "quotes": 0},
    "pet": {"agent": 31, "mode": 0, "target": 0, "owner": PLAYER, "name": []},
    "item": {"file": 1, "type": 5, "material": 0, "color": 0, "value": 10, "flags": 0, "quantity": 1, "formula": 0,
             "salvageable": True, "profession": 0, "customized": False, "model": 9, "codes": [], "base_name": None,
             "name": None, "bag": {"inventory": 1, "id": 60, "slot": 0, "type": 1}, "equipped": False},
    "bags": {"gold": 500, "storage_gold": 900, "bags": [
        {"type": 1, "slot": n, "id": 60 + n, "item": 0, "size": 20, "items": []} for n in range(5)]},
    "bar": {"disabled": 0, "slots": [
        {"skill": n + 1, "copy": 0, "adrenaline": 0, "recharge": 0, "queued": False} for n in range(8)]},
    "quests": {"active": 0, "quests": [{"id": 9, "state": 1, "from": 1, "to": 2, "marker": None}
               | dict.fromkeys(("location", "name", "npc", "description", "objectives"), [])]},
    "windows": [{"handler": 7, "name": 8, "flags": n % 2, "content": 32, "property": n, "title": []} for n in range(4)],
    "effects": {"effects": [], "buffs": [{"skill": 4, "id": 44, "target": PLAYER}]},
}  # fmt: skip


def answer(question, *args):
    """Stands for Eden's answers in the middle of a frame."""
    return ANSWERS.get(question)


def more(question, *args):
    return MORE.get(question, ANSWERS.get(question))


SCREEN = {"size": [1280, 800], "seconds": 0.016, "input": []}


def run(given, **screen):
    """A frame: its orders and its drawing."""
    answer = eden_boot.frame(json.dumps({"state": given, "screen": SCREEN | screen}))
    end = 4 + int.from_bytes(answer[:4], "little")
    return answer[4:end].decode(), answer[end:]


class Adapter(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        folder = pathlib.Path(cls.dir.name)
        cls.console = folder / "console.txt"
        script = HERE.parent.parent / "scripts" / "first_step.py"
        eden_boot.start(
            json.dumps(
                {
                    "reforged": REFORGED,
                    "script": str(script),
                    "widgets": False,
                    "console": str(cls.console),
                    "account": "",
                    "window": 0,
                    "world": 0,
                }
            )
        )
        import eden_state

        eden_state.ask = answer
        # Nothing runs before the first map, on a PvP map or on an unknown one.
        for gated in (None, state(flags=1), state(flags=None)):
            assert run(gated) == ("", b"")
        assert eden_boot._stage == "waiting"
        # The script starts a frame or two after the library.
        cls.first = next((orders for _ in range(5) if (orders := run(state())[0])), "")
        cls.text = cls.console.read_text(encoding="utf-8")

    @classmethod
    def tearDownClass(cls):
        eden_boot.stop("")
        cls.dir.cleanup()

    def show(self, given):
        """A frame through the callbacks: Reforged clears its frame cache there."""
        run(given)

    def test_1_the_script_reads_and_walks(self):
        self.assertIn("map 148, outpost False, explorable True", self.text)
        self.assertIn("player 10 at 100, 50, health 0.50", self.text)
        self.assertIn("3 other agents: 1 enemies, 1 NPCs, 0 gadgets", self.text)
        self.assertNotIn("[Error] [Script]", self.text)
        # Reforged asks for the combat events by itself.
        self.assertEqual(self.first.splitlines(), ["events\t1", "move\t500.0\t50.0"])

    def test_2_the_script_arrives(self):
        self.assertEqual(run(state(x=490.0))[0], "")
        self.assertIn("arrived at 490, 50", self.console.read_text(encoding="utf-8"))

    def test_3_loading(self):
        from Py4GWCoreLib import Map, Player

        self.assertEqual(run(None)[0], "")
        self.assertTrue(Map.IsMapLoading())
        self.assertFalse(Player.IsPlayerLoaded())
        self.assertEqual(eden_boot._stage, "running")

    def test_agents(self):
        from Py4GWCoreLib import Agent, AgentArray, Map

        self.show(state())
        self.assertEqual(Agent.GetModelScale1(NPC), (24.0, 72.5))
        self.show(None)
        self.show(state())
        self.assertEqual(Agent.GetInstanceFrames(NPC), 0)
        self.show(state())
        self.show(state())
        self.assertEqual(Agent.GetInstanceFrames(NPC), 2)
        # Another map, under the same ids.
        other = state()
        other["map"]["uptime"] = 10
        self.show(other)
        self.assertEqual(Agent.GetInstanceFrames(NPC), 0)
        self.assertEqual(Agent.GetModelScale3(ITEM), (24.0, 72.5))
        self.assertTrue(Agent.IsDead(ENEMY))
        self.assertTrue(Agent.IsAlive(PLAYER))
        self.assertEqual(Agent.GetAllegiance(ENEMY)[0], 3)
        self.assertEqual(Agent.GetXY(ENEMY), (300.0, 0.0))
        self.assertTrue(Agent.IsItem(ITEM))
        self.assertEqual(AgentArray.GetDeadEnemyArray(), [ENEMY])
        self.assertEqual(AgentArray.GetItemArray(), [ITEM])
        self.assertFalse(Map.IsInCinematic())
        self.show(state() | {"map": state()["map"] | {"cinematic": True}})
        self.assertTrue(Map.IsInCinematic())

    def test_what_is_missing_says_so(self):
        import PyPacketSniffer
        from Py4GWCoreLib import Agent

        self.show(state())
        with self.assertRaisesRegex(NotOnEden, "PyPacketSniffer.PacketSniffer.instance is not available on Eden yet"):
            PyPacketSniffer.PacketSniffer.instance()
        with self.assertRaises(NotOnEden):
            Agent.GetOvercast(PLAYER)

    def test_what_a_question_answers(self):
        from Py4GWCoreLib import Agent, GWContext, Player

        self.show(state())
        self.assertEqual(Player.GetTargetID(), ENEMY)
        self.assertEqual(Player.GetExperience(), 900)
        self.assertEqual(GWContext.World.GetContext().max_kurzick, 5000)
        self.assertEqual(Agent.GetWeaponType(PLAYER), (7, "Sword"))
        self.assertIsNone(GWContext.Guild.GetContext())

    def test_the_pet(self):
        import PyParty

        pet = PyParty.PyParty().GetPetInfo(0)
        self.assertEqual((pet.agent_id, pet.behavior, pet.pet_name), (0, 0, ""))
        self.assertFalse(PyParty.set_pet_behavior(1))

    def test_what_agents_do(self):
        import struct

        import PyAgentEvents as events

        kinds, half = events.PyEventType, int.from_bytes(struct.pack("<f", -0.5), "little")
        events.enable()
        rows = [["n", 60, 10, 11, 5], ["f", 16, 11, 10, half], ["f", 55, 11, 10, half], ["n", 20, 11, 10, 7],
                ["r", 5, 10, 0, 8], ["n", 52, 10, 0, 3], ["n", 999, 10, 0, 1]]  # fmt: skip
        # Past the frame: Reforged empties the list in it.
        events._take(rows)
        self.assertEqual(
            [event.as_tuple()[1:] for event in events.get_and_clear_events()],
            [
                (kinds.SKILL_ACTIVATED, 10, 5, 11, 0.0),
                (kinds.DAMAGE, 11, 0, 10, -0.5),
                (kinds.ARMOR_IGNORING, 11, 0, 10, -0.5),
                (kinds.EFFECT_ON_TARGET, 10, 7, 11, 0.0),
                (kinds.SKILL_RECHARGE, 10, 5, 0, 8.0),
                (kinds.ENERGY_GAINED, 10, 0, 0, 3.0),
            ],
        )
        events.disable()

    def _in_eden(self, act):
        """`act` inside a frame, then the orders of the next frames."""
        import PyCallback
        from Py4GWCoreLib import ActionQueueManager

        todo, came, wrong = [act], [], []

        def once():
            try:
                if todo:
                    todo.pop()()
                ActionQueueManager().ProcessAll()
            except Exception as failure:
                wrong.append(failure)

        host = PyCallback.PyCallback
        host.Register("Act", PyCallback.Phase.Update, once, 1, PyCallback.Context.Draw)
        for _ in range(20):
            came += [line for line in run(state(x=490.0))[0].splitlines() if not line.startswith("move\t")]
            if came or wrong:
                break
            time.sleep(0.02)
        host.RemoveByName("Act")
        self.assertEqual(wrong, [])
        return came

    def test_every_action(self):
        """Reforged's own calls become the orders Eden carries out."""
        import eden_state
        import Py4GWCoreLib
        import PyEffects
        import PyItem
        import PyListeners
        import PyMap
        import PyTrade

        names = {
            **vars(Py4GWCoreLib), "PyEffects": PyEffects, "PyItem": PyItem, "PyListeners": PyListeners,
            "PyMap": PyMap, "PyTrade": PyTrade,
        }  # fmt: skip
        eden_state.ask = more
        self.addCleanup(setattr, eden_state, "ask", answer)
        for line in (HERE / "actions.txt").read_text(encoding="utf-8").split("\n"):
            if line and not line.startswith("#"):
                call, order, _ = line.split(" | ")
                with self.subTest(call):
                    self.assertEqual(self._in_eden(lambda: eval(call, names)), [order])

    def test_the_game_s_windows(self):
        import eden_state
        from PyDialog import PyDialog

        eden_state.ask = more
        self.addCleanup(setattr, eden_state, "ask", answer)
        run(state())
        self.assertEqual([w.dialog_id for w in PyDialog.enumerate_available_dialogs()], [1, 3])
        info = PyDialog.get_dialog_info(3)
        self.assertEqual((info.property_id, info.event_handler, PyDialog.read_dialog_content_id(3)), (3, 7, 32))
        self.assertEqual((PyDialog.read_dialog_flags(99), PyDialog.is_dialog_available(0)), (0, False))
        self.assertEqual([(s.dialog_id, s.pending) for s in PyDialog.get_dialog_text_decode_status()], [(1, True), (3, True)])

    def test_what_few_scripts_ask(self):
        """Morale, minions, modes, hands, animation, guild, NPC model, owner."""
        import eden_state
        from placeholders import NotOnEden
        from Py4GWCoreLib import Agent, Party, Player

        flags = {"npc": 0x18}

        def answers(question, *args):
            found = more(question, *args)
            return found | {"npc": [9000, flags["npc"]]} if question == "agent" else found

        eden_state.ask = answers
        self.addCleanup(setattr, eden_state, "ask", answer)
        self.show(state())
        self.assertEqual(Party.GetPartyMorale(), [(PLAYER, 85)])
        self.assertEqual(Player.GetControlledMinions(), [(PLAYER, 3), (21, 3)])
        self.assertEqual((Player.GetAccountFlags(), Player.IsReforged(), Player.IsMelandrusAccord()), (5, True, False))
        self.assertEqual(Agent.GetWeaponExtraData(PLAYER), (31, 27, 32, 24))
        self.assertEqual((Agent.GetAnimationID(NPC), Agent.GetAnimationSpeed(NPC)), (0x99, 1.5))
        self.assertEqual(Agent.GetGuildID(PLAYER), 7)
        self.assertEqual((Agent.GetNPCFlags(ENEMY), Agent.IsFleshy(ENEMY)), (0x18, True))
        self.assertEqual(Agent.GetOwnerID(ENEMY), 0)
        flags["npc"] = 0x100
        self.show(state())
        self.assertFalse(Agent.IsFleshy(ENEMY))
        with self.assertRaises(NotOnEden):
            Agent.GetOwnerID(ENEMY)

    def test_flags_alcohol_and_listeners(self):
        import eden_state
        import PyEffects
        import PyListeners
        from Py4GWCoreLib import GWContext, Party

        eden_state.ask = lambda question, *args: int(args[0] in ("hide_known_skills", "cinematic_skip")) \
            if question == "listener" else more(question, *args)  # fmt: skip
        self.addCleanup(setattr, eden_state, "ask", answer)
        self.addCleanup(PyListeners._on.clear)
        self.addCleanup(PyListeners._wanted.clear)
        seen = []

        def look():
            heroes = Party.Heroes
            seen.extend([heroes.IsAllFlagged(), heroes.GetAllFlag(), heroes.IsHeroFlagged(1)])
            world = GWContext.World.GetContext()
            (flag,) = world.hero_flags
            seen.extend([world.all_flag.x, flag.agent_id, flag.flag, flag.locked_target_id])
            seen.extend([PyEffects.PyEffects.GetAlcoholLevel(), PyEffects.PyEffects.GetAlcoholTimeRemaining()])
            seen.extend(map(PyListeners.is_enabled, ("cinematic_skip", "skill_list_filter", "auto_cancel_ua", "x")))
            PyListeners.disable("skill_list_filter")

        orders = self._in_eden(look)
        self.assertEqual(seen, [True, (5.0, 6.0), False, 5.0, 21, None, ENEMY, 3, 60000, True, True, False, False])
        self.assertEqual(
            orders, ["listener\thide_known_skills\t0", "listener\thide_nonelites_on_capture\t0"]
        )
        # Off keeps which parts were wanted.
        self.assertTrue(PyListeners.get_hide_known_skills())
        orders = self._in_eden(lambda: PyListeners.enable("skill_list_filter"))
        self.assertIn("listener\thide_known_skills\t1", orders)

    def test_the_shared_record(self):
        """This account's slot, under a name no real window uses."""
        import os

        import eden_shared
        from Py4GWCoreLib.GlobalCache.shared_memory_src import Globals

        was = Globals.SHMEM_SHARED_MEMORY_FILE_NAME
        Globals.SHMEM_SHARED_MEMORY_FILE_NAME = f"Eden_Adapter_Test_{os.getpid()}"
        self.addCleanup(setattr, Globals, "SHMEM_SHARED_MEMORY_FILE_NAME", was)
        self.show(state())
        writers = [eden_shared.Writer(f"{name}@example.test", id) for name, id in (("one", 111), ("two", 222))]
        for writer in (*writers, *writers):
            writer._progress = lambda slot: None
            writer.update()
        table = writers[0]._all
        used = [(s.AccountEmail, k.HWND) for s, k in zip(table.AccountData, table.Keys) if s.IsSlotActive]
        self.assertEqual(used, [("one@example.test", 111), ("two@example.test", 222)])
        slot = table.AccountData[0]
        self.assertEqual((slot.AgentData.AgentID, slot.AgentData.Health.Current), (PLAYER, 0.5))
        self.assertTrue(slot.AgentPartyData.IsPartyLeader and table.HeroAIOptions[5].Combat)
        writers[0].close()
        left = [s.AccountEmail for s in writers[1]._all.AccountData if s.IsSlotActive]
        self.assertEqual(left, ["two@example.test"])
        del table, slot
        writers[1].close()

    def test_windows(self):
        """A script's window is drawn, takes the mouse and answers a click."""
        import PyCallback
        import PyImGui

        clicks = []

        def draw():
            PyImGui.set_next_window_pos((100, 100))
            if PyImGui.begin("Test"):
                clicks.append(PyImGui.button("press", 80, 30))
                for colour in ((0, 0.7, 0, 1), [0, 0.7, 0, 1]):
                    PyImGui.text_colored("Runs", colour)
                    PyImGui.text_colored(colour, "Runs")
            PyImGui.end()

        host = PyCallback.PyCallback
        host.Register("Test", PyCallback.Phase.Update, draw, 1, PyCallback.Context.Draw)
        self.addCleanup(host.RemoveByName, "Test")
        at = ["pointer", 130, 145]
        run(state(), input=[at])
        run(state(), input=[at])
        _, drawing = run(state(), input=[at, ["button", 0, True]])
        self.assertEqual(int.from_bytes(drawing[:4], "little") & 1, 1)
        run(state(), input=[["button", 0, False]])
        run(state())
        self.assertEqual(clicks.count(True), 1)
        # Each later click counts, also with press and release in one frame.
        for _ in range(3):
            run(state(), input=[["button", 0, True]])
            run(state(), input=[["button", 0, False]])
        run(state(), input=[["button", 0, True], ["button", 0, False]])
        run(state())
        run(state())
        self.assertEqual(clicks.count(True), 5)
        _, drawing = run(state(), input=[["pointer", 1200, 600]])
        _, drawing = run(state())
        self.assertEqual(int.from_bytes(drawing[:4], "little") & 1, 0)

    def test_an_unknown_side_is_not_guessed(self):
        from Py4GWCoreLib import Agent, AgentArray

        given = state()
        given["agents"][1]["allegiance"] = None
        self.show(given)
        self.assertNotIn(ENEMY, AgentArray.GetEnemyArray())
        with self.assertRaises(NotOnEden):
            Agent.GetAllegiance(ENEMY)


if __name__ == "__main__":
    unittest.main()

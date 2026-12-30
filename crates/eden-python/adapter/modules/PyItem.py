"""Items, by the rules of the DLL (`src/GW/context/item.cpp`)."""

from enum import IntEnum

import eden_state
import eden_text


class Rarity(IntEnum):
    White = 0
    Blue = 1
    Purple = 2
    Gold = 3
    Green = 4


_WEAPONS = {2, 5, 12, 15, 22, 24, 26, 27, 32, 35, 36}
_ARMOR = {4, 7, 13, 16, 19}
_TYPES = {
    0: "Salvage", 2: "Axe", 3: "Bag", 4: "Boots", 5: "Bow", 6: "Bundle", 7: "Chestpiece",
    8: "Rune_Mod", 9: "Usable", 10: "Dye", 11: "Materials_Zcoins", 12: "Offhand", 13: "Gloves",
    15: "Hammer", 16: "Headpiece", 17: "CC_Shards", 18: "Key", 19: "Leggings", 20: "Gold_Coin",
    21: "Quest_Item", 22: "Wand", 24: "Shield", 26: "Staff", 27: "Sword", 29: "Kit",
    30: "Trophy", 31: "Scroll", 32: "Daggers", 33: "Present", 34: "Minipet", 35: "Scythe",
    36: "Spear", 43: "Storybook", 44: "Costume", 45: "Costume_Headpiece", 255: "Unknown",
}
_COLORS = {
    0: "NoColor", 2: "Blue", 3: "Green", 4: "Purple", 5: "Red", 6: "Yellow", 7: "Brown",
    8: "Orange", 9: "Silver", 10: "Black", 11: "Gray", 12: "White", 13: "Pink",
}
# The bags' kinds, and the game's own number for the worn items.
_CARRIED, _EQUIPPED, _STORAGE, _MATERIALS = 1, 2, 4, 5
_ZCOINS = (31202, 31203, 31204)


def _item(item_id):
    return eden_state.asked("item", int(item_id)) if item_id else None


class ItemModifier:
    def __init__(self, mod_value):
        self._mod = mod_value

    def GetIdentifier(self):
        return self._mod >> 16

    def GetArg1(self):
        return self._mod >> 8 & 0xFF

    def GetArg2(self):
        return self._mod & 0xFF

    def GetArg(self):
        return self._mod & 0xFFFF

    def IsValid(self):
        return self._mod != 0

    def GetModBits(self):
        return f"{self._mod:032b}"

    def GetIdentifierBits(self):
        return f"{self.GetIdentifier():016b}"

    def GetArg1Bits(self):
        return f"{self.GetArg1():08b}"

    def GetArg2Bits(self):
        return f"{self.GetArg2():08b}"

    def GetArgBits(self):
        return f"{self.GetArg():016b}"

    def ToString(self):
        return (
            f"ItemModifier [Identifier: {self.GetIdentifier()}, Arg1: {self.GetArg1()}, "
            f"Arg2: {self.GetArg2()}, Arg: {self.GetArg()}]"
        )


class _Numbered:
    def __init__(self, value=0):
        self._value = int(value)

    def ToInt(self):
        return self._value

    def __eq__(self, other):
        return isinstance(other, type(self)) and self._value == other._value

    def __hash__(self):
        return hash(self._value)


class ItemTypeClass(_Numbered):
    def GetName(self):
        return _TYPES.get(self._value, "Unknown")


class DyeColorClass(_Numbered):
    def ToString(self):
        return _COLORS.get(self._value, "Unknown")


class DyeInfo:
    def __init__(self, color=0):
        self.dye_tint = color & 0xFF
        self.dye1, self.dye2, self.dye3, self.dye4 = (
            DyeColorClass(color >> shift & 0xF) for shift in (8, 12, 16, 20)
        )

    def ToString(self):
        colors = (self.dye1, self.dye2, self.dye3, self.dye4)
        text = ", ".join(f"Dye{i}: {color.ToString()}" for i, color in enumerate(colors, 1))
        return f"Dye Tint: {self.dye_tint}, {text}"


class PyItem:
    def __init__(self, item_id):
        self.item_id = int(item_id)
        self.name = ""
        self._fill({}, None)
        self.GetContext()

    def GetContext(self):
        given = _item(self.item_id)
        if given:
            self._fill(given, given["bag"])

    def _fill(self, item, bag):
        flags, kind = item.get("flags") or 0, item.get("type", 255)
        self._name, self._base = item.get("name"), item.get("base_name")
        now = eden_state.now
        self.agent_id = next(
            (a["id"] for a in now["agents"] if a["kind"] == "item" and a["model"] == self.item_id), 0
        ) if now and item else 0
        self.agent_item_id = self.item_id if item else 0
        self.modifiers = [ItemModifier(code) for code in item.get("codes", ())]
        mods = {mod.GetIdentifier(): mod for mod in reversed(self.modifiers)}
        kit = mods[0x25E8].GetArg1() if 0x25E8 in mods else 0
        tome = mods[0x2788].GetArg2() if 0x2788 in mods else 0
        self.is_customized = bool(item.get("customized"))
        self.item_type = ItemTypeClass(kind)
        self.dye_info = DyeInfo(item.get("color") or 0)
        self.value = item.get("value") or 0
        self.interaction = flags
        self.model_id = item.get("model") or 0
        self.model_file_id = item.get("file") or 0
        self.item_formula = item.get("formula") or 0
        self.is_material_salvageable = int(item.get("salvageable") or 0)
        self.quantity = item.get("quantity") or 0
        self.equipped = int(bool(item.get("equipped")))
        self.profession = item.get("profession") or 0
        self.slot = bag["slot"] if bag else 0
        self.is_stackable = bool(flags & 0x80000)
        self.is_inscribable = bool(flags & 0x8000000)
        self.is_zcoin = self.model_file_id in _ZCOINS
        self.is_material = kind == 11 and not self.is_zcoin
        self.is_rarity_green = bool(flags & 0x10)
        self.is_rarity_gold = bool(flags & 0x20000)
        self.is_rarity_purple = bool(flags & 0x400000)
        # The first letter of a coded blue name.
        self.is_rarity_blue = bool(self._name and self._name[0] == 0xA3F)
        self.rarity = (
            Rarity.Green if self.is_rarity_green
            else Rarity.Gold if self.is_rarity_gold
            else Rarity.Purple if self.is_rarity_purple
            else Rarity.Blue if self.is_rarity_blue
            else Rarity.White
        )
        self.uses = mods[0x2458].GetArg2() if 0x2458 in mods else self.quantity
        self.is_id_kit = kit == 1
        self.is_expert_salvage_kit = kit == 2
        self.is_lesser_kit = kit == 3
        self.is_perfect_salvage_kit = kit == 6
        self.is_salvage_kit = kit in (2, 3, 6)
        self.is_tome = 15 < tome < 36
        self.is_weapon = kind in _WEAPONS
        self.is_armor = kind in _ARMOR
        self.is_usable = bool(flags & 0x1000000)
        self.is_salvageable = self._salvageable(kind)
        home = bag["type"] if bag else 0
        self.is_inventory_item = home in (_CARRIED, _EQUIPPED)
        self.is_storage_item = home in (_STORAGE, _MATERIALS)
        self.is_rare_material = 0x2508 in mods and mods[0x2508].GetArg1() > 11
        self.is_offered_in_trade = False
        self.is_sparkly = not flags & 0x2000
        self.is_identified = bool(flags & 1)
        self.is_prefix_upgradable = not flags & 0x4000
        self.is_suffix_upgradable = not flags & 0x8000
        self.is_tradable = not flags & 0x100
        self.is_inscription = flags & 0x25000000 == 0x25000000

    def _salvageable(self, kind):
        if self.item_formula == 0x5DA or self.is_usable or self.is_rarity_green:
            return False
        if kind == 30:
            return self.rarity == Rarity.White and bool(self.is_material_salvageable)
        if kind in (0, 17):
            return True
        if kind == 11:
            return bool(self.is_material_salvageable)
        return self.is_weapon or self.is_armor

    def IsItemValid(self, id):
        return _item(id) is not None

    def RequestName(self):
        _names.request(self.item_id)

    def IsItemNameReady(self):
        return _names.ready(self.item_id)

    def GetName(self):
        return _names.get(self.item_id) or "No Item"

    def GetNameEnc(self):
        return eden_text.raw(self._name)

    def GetCompleteNameEnc(self):
        return eden_text.raw(self._name)

    def GetSingleItemName(self):
        return eden_text.raw(self._name)


_names = eden_text.Requests(lambda id: (_item(id) or {}).get("name"))


def _bags():
    return (eden_state.asked("bags") or {"bags": []})["bags"]


def _gold():
    given = eden_state.asked("bags")
    return (given["gold"], given["storage_gold"]) if given else (0, 0)


def _order(name, *args):
    if eden_state.now is None:
        return False
    eden_state.order(name, *(int(arg) for arg in args))
    return True


def _with(item_id, name, *args):
    return _item(item_id) is not None and _order(name, *args)


def use_item_by_id(item_id):
    return _with(item_id, "use_item", item_id)


def equip_item_by_id(item_id, agent_id=0):
    return _with(item_id, "equip", item_id, agent_id)


def drop_item_by_id(item_id, quantity):
    return _with(item_id, "drop", item_id, quantity)


def pick_up_item_by_id(item_id, call_target=0):
    now = eden_state.now
    for agent in now["agents"] if now else ():
        if agent["kind"] == "item" and agent["model"] == item_id:
            return _order("interact", agent["id"], bool(call_target))
    return False


def move_item(item_id, bag_id, slot, quantity=0):
    return _with(item_id, "move_item", item_id, bag_id, slot, quantity)


def _of_model(model_id, bag_start, bag_end):
    for bag in _bags():
        if bag["slot"] is not None and bag_start <= bag["slot"] + 1 <= bag_end:
            yield from (item for item in bag["items"] if item[2] == model_id)


def use_item_by_model_id(model_id, bag_start=1, bag_end=4):
    item = next(_of_model(model_id, bag_start, bag_end), None)
    return item is not None and use_item_by_id(item[0])


def count_item_by_model_id(model_id, bag_start=1, bag_end=4):
    return sum(item[3] for item in _of_model(model_id, bag_start, bag_end))


def get_gold_amount_on_character():
    return _gold()[0]


def get_gold_amount_in_storage():
    return _gold()[1]


def drop_gold(amount=1):
    return get_gold_amount_on_character() >= amount and _order("drop_gold", amount)


# What the character and the storage can hold.
_CARRY, _STORE = 100_000, 1_000_000


def deposit_gold(amount=0):
    """0 for as much as goes in. Returns what was moved."""
    carried, stored = _gold()
    moved = min(amount or carried, carried, _STORE - stored)
    return moved if moved > 0 and change_gold(carried - moved, stored + moved) else 0


def withdraw_gold(amount=0):
    carried, stored = _gold()
    moved = min(amount or stored, stored, _CARRY - carried)
    return moved if moved > 0 and change_gold(carried + moved, stored - moved) else 0


def change_gold(character_gold, storage_gold):
    return _order("gold", character_gold, storage_gold)


def salvage_start(salvage_kit_id, item_id):
    return _with(item_id, "salvage", salvage_kit_id, item_id)


def identify_item(identification_kit_id, item_id):
    return _with(item_id, "identify", identification_kit_id, item_id)


def salvage_session_cancel():
    return _order("salvage_cancel")


def salvage_session_done():
    return _order("salvage_done")


def salvage_materials():
    return _order("salvage_materials")


def destroy_item(item_id):
    return _with(item_id, "destroy", item_id)


def open_xunlai_window(anniversary_pane_unlocked=True):
    return _order("storage")


def get_is_storage_open():
    return bool(eden_state.asked("storage"))


def can_access_xunlai_chest():
    now = eden_state.now
    return bool(now and now["map"]["outpost"])

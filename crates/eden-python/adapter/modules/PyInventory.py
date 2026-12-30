"""The bags and what is done with items, over `PyItem`."""

import eden_state
import PyItem as _item

_EQUIPPED = 22


def _bag(bag_id):
    """By the game's number: 1 the backpack, 22 what is worn."""
    for bag in _item._bags():
        if bag_id == (_EQUIPPED if bag["type"] == _item._EQUIPPED else (bag["slot"] or 0) + 1):
            return bag
    return None


def get_bag(bag_id):
    bag = _bag(bag_id)
    kind = bag["type"] if bag else 0
    return {
        "id": bag_id,
        "items_count": len(bag["items"]) if bag else 0,
        "container_item": (bag["item"] or 0) if bag else 0,
        "size": bag["size"] if bag else 0,
        "is_inventory_bag": kind == _item._CARRIED,
        "is_storage_bag": kind == _item._STORAGE,
        "is_material_storage": kind == _item._MATERIALS,
        "items": [
            {"item_id": item, "slot": slot, "model_id": model, "quantity": quantity}
            for item, slot, model, quantity in (bag["items"] if bag else ())
        ],
    }


class Bag:
    def __init__(self, id, name=""):
        self.id, self.name = int(id), name
        self.GetContext()

    def GetContext(self):
        bag = get_bag(self.id)
        self.container_item = bag["container_item"]
        self.items_count = bag["items_count"]
        self.is_inventory_bag = bag["is_inventory_bag"]
        self.is_storage_bag = bag["is_storage_bag"]
        self.is_material_storage = bag["is_material_storage"]

    def GetItems(self):
        return get_bag(self.id)["items"]

    def GetItemCount(self):
        return get_bag(self.id)["items_count"]

    def GetSize(self):
        return get_bag(self.id)["size"]


def salvage(salv_kit_id, item_id):
    if _item.PyItem(salv_kit_id).is_salvage_kit and _item.PyItem(item_id).is_salvageable:
        _item.salvage_start(salv_kit_id, item_id)


def accept_salvage_window():
    """The window's button: the materials."""
    _item.salvage_materials()


def get_hovered_item_id():
    return eden_state.asked("hovered_item") or 0


class PyInventory:
    def GetHoveredItemID(self):
        return get_hovered_item_id()

    def PickUpItem(self, item_id, call_target=False):
        _item.pick_up_item_by_id(item_id, call_target)

    def DropItem(self, item_id, quantity=1):
        _item.drop_item_by_id(item_id, quantity)

    def EquipItem(self, item_id, agent_id):
        _item.equip_item_by_id(item_id, agent_id)

    def UseItem(self, item_id):
        _item.use_item_by_id(item_id)

    def DestroyItem(self, item_id):
        _item.destroy_item(item_id)

    def IdentifyItem(self, id_kit_id, item_id):
        _item.identify_item(id_kit_id, item_id)

    def OpenXunlaiWindow(self):
        _item.open_xunlai_window()

    def GetIsStorageOpen(self):
        return _item.get_is_storage_open()

    def GetGoldAmount(self):
        return _item.get_gold_amount_on_character()

    def GetGoldAmountInStorage(self):
        return _item.get_gold_amount_in_storage()

    def DepositGold(self, amount):
        _item.deposit_gold(amount)

    def WithdrawGold(self, amount):
        _item.withdraw_gold(amount)

    def DropGold(self, amount):
        _item.drop_gold(amount)

    def MoveItem(self, item_id, bag_id, slot, quantity=1):
        _item.move_item(item_id, bag_id, slot, quantity)

    def Salvage(self, salv_kit_id, item_id):
        salvage(salv_kit_id, item_id)

    def AcceptSalvageWindow(self):
        accept_salvage_window()

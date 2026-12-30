"""Trading with another player, through the trade window's own rules."""

import eden_state


def _trade():
    return eden_state.asked("trade") or {"open": False, "submitted": False, "mine": []}


def _order(able, name, *args):
    if able:
        eden_state.order(name, *(int(arg) for arg in args))
    return bool(able)


def open_trade_window(agent_id):
    return _order(agent_id, "trade_ask", agent_id)


def accept_trade():
    return _order(_trade()["open"], "trade_accept")


def cancel_trade():
    return _order(_trade()["open"], "trade_cancel")


def change_offer():
    return _order(_trade()["submitted"], "trade_change")


def submit_offer(gold):
    trade = _trade()
    return _order(trade["open"] and not trade["submitted"], "trade_submit", gold)


def remove_item(item_id):
    return _order(is_item_offered(item_id), "trade_take_back", item_id)


def offer_item(item_id, quantity=0):
    return _order(_trade()["open"], "trade_offer", item_id, quantity)


def is_item_offered(item_id):
    return any(item == item_id for item, _ in _trade()["mine"])

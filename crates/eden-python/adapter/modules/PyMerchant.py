"""The open merchant, trader, crafter or collector."""

import eden_state

_BUY, _COLLECT, _CRAFT, _SELL, _TRADER_BUY, _TRADER_SELL = 1, 2, 3, 11, 12, 13
_NONE = {"pages": [], "trader_buy": [], "trader_sell": [], "quote": [0, 0], "done": 0}
# What was asked for since: the DLL says "not yet" until the answer.
_asked_quote = None
_deals = None


def _merchant():
    return eden_state.asked("merchant") or _NONE


def _list(values):
    return ",".join(str(int(value)) for value in values)


def transact_items(type, gold_give=0, give_item_ids=(), give_quantities=(), gold_recv=0,
                   recv_item_ids=(), recv_quantities=()):
    global _deals
    _deals = _merchant()["done"]
    eden_state.order(
        "trade", int(type),
        int(gold_give), _list(give_item_ids), _list(give_quantities),
        int(gold_recv), _list(recv_item_ids), _list(recv_quantities),
    )
    return True


def request_quote(type, give_item_ids=(), recv_item_ids=()):
    global _asked_quote
    # A new answer for the same item can be the same price: the count tells.
    _asked_quote = _merchant()["quotes"] if eden_state.now else 0
    eden_state.order("quote", int(type), 0, _list(give_item_ids), "", 0, _list(recv_item_ids), "")
    return True


class PyMerchant:
    def trader_buy_item(self, item_id, cost):
        return transact_items(_TRADER_BUY, gold_give=cost, recv_item_ids=[item_id])

    def trader_sell_item(self, item_id, price):
        return transact_items(_TRADER_SELL, give_item_ids=[item_id], gold_recv=price)

    def trader_request_quote(self, item_id):
        return request_quote(_TRADER_BUY, recv_item_ids=[item_id])

    def trader_request_sell_quote(self, item_id):
        return request_quote(_TRADER_SELL, give_item_ids=[item_id])

    def merchant_buy_item(self, item_id, cost):
        return transact_items(_BUY, gold_give=cost, recv_item_ids=[item_id])

    def merchant_sell_item(self, item_id, price):
        return transact_items(_SELL, give_item_ids=[item_id], gold_recv=price)

    def crafter_buy_item(self, item_id, cost, give_item_ids, give_item_quantities):
        return self._for_items(_CRAFT, item_id, cost, give_item_ids, give_item_quantities)

    def collector_buy_item(self, item_id, cost, give_item_ids, give_item_quantities):
        return self._for_items(_COLLECT, item_id, cost, give_item_ids, give_item_quantities)

    def _for_items(self, kind, item_id, cost, give, quantities):
        return len(give) == len(quantities) and transact_items(
            kind, cost, give, quantities, recv_item_ids=[item_id]
        )

    def get_merchant_item_list(self):
        return [item for page in _merchant()["pages"] for item in page["items"]]

    def get_trader_item_list(self):
        return _merchant()["trader_buy"] or self.get_merchant_item_list()

    def get_trader_item_list2(self):
        return []

    def _quote(self):
        given = _merchant()
        return None if _asked_quote is not None and given["quotes"] == _asked_quote else given["quote"]

    def get_quoted_value(self):
        quote = self._quote()
        return quote[1] if quote and quote[0] else -1

    def get_quoted_item_id(self):
        quote = self._quote()
        return quote[0] if quote else 0

    def is_transaction_complete(self):
        return _deals is not None and _merchant()["done"] != _deals

    def update(self):
        pass

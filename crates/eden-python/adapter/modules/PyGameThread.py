"""Scripts already run on the game's thread, one after the other: what is
enqueued runs at once, as the DLL does for a call from its own thread."""


def clear_calls():
    pass


def is_in_game_thread():
    return True


def enqueue(fn):
    fn()

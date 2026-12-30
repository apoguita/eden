"""The chat: what the player says, and lines only the player sees."""

import eden_state


def _say(text):
    if eden_state.now is None or not text:
        return False
    # A line is one line, and a tab would end the order.
    eden_state.order("chat", " ".join(text.split()))
    return True


def get_is_typing():
    return bool(eden_state.asked("typing"))


def send_chat(channel, msg):
    """`channel` is the game's letter: `!` all, `@` guild, `#` party, `$` trade,
    `%` alliance, `/` a command."""
    letter = channel if isinstance(channel, str) else chr(channel)
    return _say(msg if letter == "!" else letter + msg)


def send_chat_by_name(sender, msg):
    return _say(f'"{sender},{msg}')


def write_chat(channel, message):
    if eden_state.now is not None:
        eden_state.order("chat_line", int(channel), " ".join(message.split()))


def write_chat_ex(channel, message, sender):
    write_chat(channel, f"{sender}: {message}")


def send_fake_chat(channel, message):
    write_chat(channel, message)


def send_fake_chat_colored(channel, message, r, g, b):
    r, g, b = (max(1, min(255, int(part))) for part in (r, g, b))
    write_chat(channel, f"<c=#{r:02X}{g:02X}{b:02X}>{message}</c>")

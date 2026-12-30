# Runs after Reforged's AvailableCharacterContext.py, in the same module.
import eden_state as _eden
import records as _records


def _character(given):
    name = "".join(map(chr, given["name"]))
    return AvailableCharacterStruct(
        player_name_enc=name, player_name_encoded_string=name, player_name=name,
        level=given["level"], is_pvp=given["pvp"], map_id=given["map"],
        primary=given["primary"], secondary=given["secondary"], campaign=given["campaign"],
    )


_records.serve(
    AvailableCharacterArray,
    _eden.per_frame(
        lambda now: AvailableCharacterArrayStruct(
            available_characters_list=[_character(c) for c in _eden.asked("characters") or ()]
        )
    ),
)

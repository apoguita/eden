# Runs after Reforged's TextContext.py, in the same module.
import eden_state as _eden
import records as _records

_known = None


def _hash(file):
    return chr((file - 1) % 0xFF00 + 0x100) + chr((file - 1) // 0xFF00 + 0x100)


def _build(now):
    global _known
    # The files do not change while Eden runs.
    if _known is None:
        given = _eden.ask("texts")
        if given is None:
            return None
        _known = TextParserStruct(
            language_id=given["language"],
            entries_per_file=given["in_a_file"],
            language_slots=[
                LanguageSlotStruct(slot_count=len(files), slot_array_ptr=1 if files else 0)
                for files in given["files"]
            ],
        )
        _known.eden_files = given["files"]
    return _known


def _slot(self, slot_idx, language=0):
    files = self.eden_files[language] if language < len(self.eden_files) else ()
    if slot_idx >= len(files):
        return None
    file = files[slot_idx]
    return TextFileSlotStruct(file_hash_ptr=file, file_hash=_hash(file) if file else "", lang_id=language)


TextParserStruct.get_file_slot = _slot
_records.serve(TextParser, _eden.per_frame(_build))

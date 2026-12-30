"""The files of `Gw.dat`, read by Eden."""

import eden_py4gw


def read_file_by_hash(file_hash):
    # Two letters hold the file's number, a third the part of the file.
    low, high, *part = (ord(letter) for letter in file_hash)
    if low < 0x100 or high < 0x100:
        return None
    return read_file_by_id((high - 0x100) * 0xFF00 + low - 0x100 + 1, part[0] - 0x100 if part else 1)


def read_file_by_id(file_id, stream_id=1):
    return eden_py4gw.bytes(f"file\t{int(file_id)}\t{int(stream_id)}") or None

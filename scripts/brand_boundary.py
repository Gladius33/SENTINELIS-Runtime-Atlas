"""Allow the exact owner-approved public product name, not other brand references."""
import re

APPROVED_BRAND = "SENTINELIS Runtime Atlas"


def strip_approved_brand(data):
    # Exact case, bounded phrase. All other restricted markers remain subject
    # to the existing scans. Secret scans must always examine unmodified bytes.
    pattern = r"(?<![A-Za-z0-9_])" + re.escape(APPROVED_BRAND) + r"(?![A-Za-z0-9_])"
    if isinstance(data, bytes):
        return re.sub(pattern.encode("ascii"), b"", data)
    return re.sub(pattern, "", data)

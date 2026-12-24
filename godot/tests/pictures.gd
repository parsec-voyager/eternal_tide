extends RefCounted
## Two pictures compared a pixel at a time, in GDScript, take half a second at a headset's size, and most of any two
## that tests compare is the same. different_runs() finds where they aren't by whole slices, compared by the engine
## (some 50 times as fast), so a test's own comparison only looks there: what it counts is the same.

## How many bytes a run is, a multiple of a pixel's 3 or 4 (32 pixels of 3)
const RUN := 96


## Where two pictures' bytes (rows of `row` bytes, pixels of 3 or 4) differ: the runs of RUN bytes, each cut off at its
## row's end, that aren't the same in both, as [first byte, the one past the last, first, past the last, ...] in order.
## (Pictures of two sizes aren't for this: check a.size() == b.size() first.)
static func different_runs(a: PackedByteArray, b: PackedByteArray, row: int) -> PackedInt32Array:
	var found := PackedInt32Array()
	if a == b:
		return found
	for start in range(0, a.size(), row):
		var end := mini(start + row, a.size())
		if a.slice(start, end) == b.slice(start, end):
			continue
		for from in range(start, end, RUN):
			var to := mini(from + RUN, end)
			if a.slice(from, to) != b.slice(from, to):
				found.append(from)
				found.append(to)
	return found

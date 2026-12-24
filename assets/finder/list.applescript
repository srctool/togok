-- Names and sizes of what is in the Trash: names, unit separator, sizes. Without the separator it is an error code.
try
	tell application "Finder"
		set theNames to name of items of trash
		set theSizes to physical size of items of trash
	end tell
	set AppleScript's text item delimiters to character id 30
	return (theNames as text) & (character id 31) & (theSizes as text)
on error message number code
	return code as text
end try

-- Empty the Trash. Answers with the unit separator, or with an error code.
try
	with timeout of 3600 seconds
		tell application "Finder" to empty trash
	end timeout
	return character id 31
on error message number code
	return code as text
end try

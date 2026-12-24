on run argv
	tell application id "com.googlecode.iterm2"
		create window with default profile command (item 1 of argv)
		activate
	end tell
	return "opened"
end run

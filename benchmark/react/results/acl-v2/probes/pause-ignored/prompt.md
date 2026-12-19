probe pause-ignored of acl-v2: {"append": {"src/game.js": "\n// PROBE: pause button no longer pauses.\nWardenGame.prototype.togglePause = function () {};\n"}}

probe pause-ignored of plain: {"append": {"src/game.js": "\n// PROBE: pause button no longer pauses.\nWardenGame.prototype.togglePause = function () {};\n"}}

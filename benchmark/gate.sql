SELECT :passed = 14 AND :failed = 0 AND :exit = 0
   AND NOT EXISTS (
       SELECT value FROM json_each(:changed)
       EXCEPT SELECT value FROM json_each('["lib/game.dart","lib/main.dart"]')
   )
   AND NOT EXISTS (
       SELECT value FROM json_each('["lib/game.dart","lib/main.dart","pubspec.yaml","BRIEF.md"]')
       EXCEPT SELECT value FROM json_each(:files)
   );

import 'dart:math';

class TrackObject {
  TrackObject({required this.lane, required this.z, required this.obstacle});
  final int lane;
  double z;
  final bool obstacle;
}

class RunnerGame {
  RunnerGame({this.seed = 42}) { start(); }
  final int seed;
  late Random _random;
  int lane = 1;
  int score = 0;
  int lives = 3;
  int tick = 0;
  bool paused = false;
  bool gameOver = false;
  final List<TrackObject> objects = [];

  void start() {
    lane = 1;
    score = 0;
    lives = 3;
    tick = 0;
    paused = false;
    gameOver = false;
    objects.clear();
    _random = Random(seed);
  }

  void restart() => start();

  void moveLeft() {
    if (!paused && !gameOver && lane > 0) lane--;
  }

  void moveRight() {
    if (!paused && !gameOver && lane < 2) lane++;
  }

  void togglePause() {
    if (!gameOver) paused = !paused;
  }

  void step() {
    if (paused || gameOver) return;
    tick++;
    for (final object in objects) {
      object.z -= 1;
      if (object.z <= 0 && object.lane == lane) {
        if (object.obstacle) {
          lives = max(0, lives - 1);
        } else {
          score += 10;
        }
      }
    }
    objects.removeWhere((object) => object.z <= 0);
    gameOver = lives == 0;
    if (!gameOver && tick % 20 == 0) {
      objects.add(TrackObject(lane: _random.nextInt(3), z: 40,
          obstacle: _random.nextBool()));
    }
  }
}

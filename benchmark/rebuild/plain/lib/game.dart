import 'dart:math';

class TrackObject {
  TrackObject({required this.lane, required this.z, required this.obstacle});
  int lane;
  double z;
  bool obstacle;
}

class RunnerGame {
  RunnerGame({this.seed = 42}) {
    start();
  }
  final int seed;
  late Random generator;
  int lane = 1, lives = 3, score = 0, tick = 0;
  bool paused = false, gameOver = false;
  final objects = <TrackObject>[];

  void start() {
    generator = Random(seed);
    lane = 1;
    lives = 3;
    score = tick = 0;
    paused = gameOver = false;
    objects.clear();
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
    for (final item in objects) {
      item.z -= 1;
      if (item.z <= 0 && item.lane == lane && !gameOver) {
        if (item.obstacle) {
          lives--;
          gameOver = lives == 0;
        } else {
          score += 10;
        }
      }
    }
    objects.removeWhere((item) => item.z <= 0);
    if (!gameOver && tick % 20 == 0) {
      objects.add(
        TrackObject(
          lane: generator.nextInt(3),
          z: 40,
          obstacle: generator.nextBool(),
        ),
      );
    }
  }
}

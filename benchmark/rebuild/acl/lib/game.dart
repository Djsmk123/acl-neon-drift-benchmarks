import 'dart:math';

class TrackObject {
  TrackObject({required this.lane, required this.z, required this.obstacle});
  int lane;
  double z;
  bool obstacle;
}

class RunnerGame {
  RunnerGame({this.seed = 42}) : random = Random(seed);
  final int seed;
  Random random;
  final List<TrackObject> objects = [];
  int tick = 0, score = 0, lives = 3, lane = 1;
  bool paused = false, gameOver = false;
  bool get flying => !paused && !gameOver;

  void start() => restart();
  void restart() {
    random = Random(seed);
    objects.clear();
    lane = 1;
    tick = 0;
    score = 0;
    lives = 3;
    paused = false;
    gameOver = false;
  }

  void moveLeft() {
    if (flying) lane = max(0, lane - 1);
  }

  void moveRight() {
    if (flying) lane = min(2, lane + 1);
  }

  void togglePause() {
    if (!gameOver) paused = !paused;
  }

  void step() {
    if (!flying) return;
    tick++;
    objects.removeWhere((object) {
      object.z--;
      if (object.z > 0) return false;
      if (object.lane == lane && !gameOver) {
        if (object.obstacle) {
          gameOver = --lives == 0;
        } else {
          score += 10;
        }
      }
      return true;
    });
    if (flying && tick % 20 == 0) {
      objects.add(
        TrackObject(
          lane: random.nextInt(3),
          z: 40,
          obstacle: random.nextBool(),
        ),
      );
    }
  }
}

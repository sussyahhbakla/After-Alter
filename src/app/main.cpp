#include <QApplication>
#include <QMainWindow>

int main(int argc, char** argv) {
  QApplication app(argc, argv);
  app.setApplicationName("After Alter");
  app.setApplicationVersion(AA_VERSION);
  QMainWindow w;
  w.resize(1600, 900);
  w.setWindowTitle("After Alter");
  w.show();
  return app.exec();
}

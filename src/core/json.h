// A small JSON value, used for the effect catalogue, settings and test dumps. Objects keep their order.
#pragma once
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace aa {

class Json {
 public:
  enum class Kind { Null, Bool, Number, String, Array, Object };
  using Array = std::vector<Json>;
  using Object = std::vector<std::pair<std::string, Json>>;

  Json() = default;
  Json(bool b) : kind_(Kind::Bool), num_(b) {}
  Json(double d) : kind_(Kind::Number), num_(d) {}
  Json(int i) : Json(double(i)) {}
  Json(unsigned i) : Json(double(i)) {}
  Json(size_t i) : Json(double(i)) {}
  Json(std::string s) : kind_(Kind::String), str_(std::move(s)) {}
  Json(const char* s) : Json(std::string(s)) {}
  Json(Array a) : kind_(Kind::Array), arr_(std::move(a)) {}
  Json(Object o) : kind_(Kind::Object), obj_(std::move(o)) {}

  /// Returns null and fills `error` ("line 3: expected ...") on bad input.
  static Json parse(std::string_view text, std::string* error = nullptr);
  /// Compact when indent < 0.
  std::string dump(int indent = -1) const;

  Kind kind() const { return kind_; }
  bool isNull() const { return kind_ == Kind::Null; }
  bool isObject() const { return kind_ == Kind::Object; }
  bool isArray() const { return kind_ == Kind::Array; }
  bool isString() const { return kind_ == Kind::String; }
  bool isNumber() const { return kind_ == Kind::Number; }
  explicit operator bool() const { return kind_ != Kind::Null; }

  double num(double fallback = 0) const { return kind_ == Kind::Number || kind_ == Kind::Bool ? num_ : fallback; }
  int integer(int fallback = 0) const { return int(num(fallback)); }
  bool boolean(bool fallback = false) const { return kind_ == Kind::Bool || kind_ == Kind::Number ? num_ != 0 : fallback; }
  const std::string& str() const { return str_; }
  std::string str(const std::string& fallback) const { return kind_ == Kind::String ? str_ : fallback; }

  size_t size() const { return kind_ == Kind::Array ? arr_.size() : obj_.size(); }
  const Array& items() const { return arr_; }
  const Object& members() const { return obj_; }
  /// Null when absent, so lookups can be chained.
  const Json& operator[](std::string_view key) const;
  const Json& operator[](size_t i) const;
  const Json& operator[](int i) const { return (*this)[size_t(i)]; }
  void set(std::string key, Json v);  // turns null into an object
  void push(Json v);                  // turns null into an array

 private:
  Kind kind_ = Kind::Null;
  double num_ = 0;
  std::string str_;
  Array arr_;
  Object obj_;
};

}  // namespace aa

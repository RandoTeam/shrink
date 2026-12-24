# Трейты, generics, lifetimes

## Три вида полиморфизма

- **Мономорфизация (generics/Trait)** — нулевая цена в рантайме, растёт размер кода.
- **Динамическая диспетчеризация (`dyn Trait`)** — общий код и меньший бинарь, цена — косвенный вызов и object safety.
- **Enum-диспетчеризация** — лучший выбор, когда набор вариантов закрыт (например, кодеки/форматы в ядре).

## Правила дизайна трейтов

- Принимайте `impl Into<T>`/`AsRef<Path>`/`&str` в публичных функциях, возвращайте конкретные типы.
- Трейты — для контракта поведения; не превращайте каждый тип в трейт «на будущее».
- Object safety: методы с `Self: Sized`, без generic-методов и без возврата `Self` по значению, иначе `dyn` невозможен.
- `#[must_use]`, `#[non_exhaustive]` на публичных enum/структурах библиотеки — обратная совместимость.
- Реализуйте `Display`/`Debug`/`From`/`TryFrom` там, где это идиоматично; `From` даёт `?` автоматически.

```rust
#[non_exhaustive]
pub enum Codec { Av1, Jxl, Avif }
pub trait Encoder {
    fn name(&self) -> &'static str;
    fn encode(&self, input: &[u8]) -> Result<Vec<u8>, EncodeError>;
}
```

## Lifetimes в типах

- `struct Parser<'a> { src: &'a [u8] }` — ок для парсеров/borrow-вью; для долгоживущих сущностей лучше owned/`Arc`.
- `impl<'a> Iterator for ...` — часто достаточно elision в методе; не добавляйте лишние параметры.
- `for<'a> Fn(&'a str)` (HRTB) — когда замыкание должно работать с любым lifetime; обычно выводится само.
- `fn foo<'a>(x: &'a T) -> impl Trait + 'a` — явно свяжите возвращаемый `impl Trait` с lifetime.

## Associated types vs generics

- `trait Sink { type Error; }` — одна реализация на тип, ошибка не параметр вызова.
- `trait Encode<T>` — параметр, если разные комбинации.
- Для трейт-объектов с associated type либо фиксируйте тип (`dyn Sink<Error = E>`), либо отказывайтесь от `dyn`.

## Проверка

- `cargo clippy` покажет лишние bound'ы (`needless_lifetimes`, `extra_unused_type_parameters`).
- Публичный API проверяйте `cargo doc --no-deps` и `cargo public-api` при наличии.

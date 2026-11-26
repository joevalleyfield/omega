# Fences in quotes in list items

Each fence below printed back with extra bytes in `panache-parser` 0.35.0.

2. item
   > quote
   >
   > ```
   > x
   > ```

- item
  > ~~~
  > indented
  > ~~~

- item
  > > ```math
  > > x
  > > ```

- item
  > - inner
  >   ```
  >   x
  >   ```

> - ```
>   x
>   ```

> - > ```
>   > x
>   > ```

## The same with CRLF

10) item
    > ```
    > x
    > ```

- item
  > ```
  > never closed

after

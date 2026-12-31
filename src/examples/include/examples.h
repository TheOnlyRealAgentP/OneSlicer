// The guided examples (Rust, src/examples).
#pragma once
#ifdef __cplusplus
extern "C" {
#endif

// A question and its answer, both JSON text (see src/lib.rs). The answer is freed with examples_free.
char *examples_ask(const char *question);
void  examples_free(char *answer);

#ifdef __cplusplus
}
#endif

# glad loader for OpenGL ES 3.2 (Android); replaces ../glad, same target name.
add_library(glad STATIC src/gles2.c src/egl.c)
target_include_directories(glad PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_link_libraries(glad PRIVATE ${CMAKE_DL_LIBS})

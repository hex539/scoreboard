load("@protobuf//bazel:java_proto_library.bzl", "java_proto_library")
load("@protobuf//bazel:proto_library.bzl", "proto_library")
load("@rules_java//java:defs.bzl", "java_library")

package(default_visibility = ["//visibility:public"])

java_library(
    name = "java",
    exports = [":java_internal"],
)

java_proto_library(
    name = "java_internal",
    visibility = ["//visibility:private"],
    deps = [":proto"],
)

proto_library(
    name = "proto",
    srcs = ["config.proto"],
    visibility = ["//visibility:private"],
    deps = [
        "//contest/proto",
        "@protobuf//:descriptor_proto",
        "@protobuf//:duration_proto",
        "@protobuf//:timestamp_proto",
    ],
)
